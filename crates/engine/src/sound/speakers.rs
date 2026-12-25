//! Whatever plays the mix: Windows' `winmm`, and the thread that keeps it fed.

use super::*;

/// How long to leave it before trying again when there's nothing to play on, or what there was has gone.
pub(super) const TRY_AGAIN: Duration = Duration::from_millis(1000);

/// What there was to play on has gone: unplugged, or taken away by Windows.
pub(super) struct Gone;

pub(super) trait Speaker: Sized {
    fn open() -> Option<Self>;
    /// Whether there's room for another buffer.
    fn has_room(&mut self) -> Result<bool, Gone>;
    fn send(&mut self, pcm: &[i16; BUF_FRAMES * 2]) -> Result<(), Gone>;
}

/// Mixes for as long as the game runs, on whatever there is to play it on. A headset that drops out is waited for, and what's
/// asked for meanwhile is let go rather than saved up.
pub(super) fn keep_playing<S: Speaker>(asked: &Mutex<Asked>, running: &AtomicBool, try_again: Duration) {
    let mut mixer = Mixer::default();
    let mut pcm = [0i16; BUF_FRAMES * 2];
    while running.load(Ordering::Relaxed) {
        if let Some(mut speaker) = S::open() {
            while running.load(Ordering::Relaxed) {
                match speaker.has_room() {
                    Ok(true) => {
                        mixer.take(asked);
                        mixer.mix(&mut pcm);
                        if speaker.send(&pcm).is_err() {
                            break;
                        }
                    }
                    Ok(false) => thread::sleep(Duration::from_millis(2)),
                    Err(Gone) => break,
                }
            }
            if !running.load(Ordering::Relaxed) {
                mixer.hush();
                mixer.mix(&mut pcm);
                let _ = speaker.send(&pcm);
                return;
            }
        }
        mixer.voices.clear();
        let gone = Instant::now();
        while gone.elapsed() < try_again && running.load(Ordering::Relaxed) {
            if let Ok(mut asked) = asked.lock() {
                asked.sounds.clear();
                asked.cars.clear();
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
}

#[cfg(windows)]
pub(super) use winmm::WaveOut;

#[cfg(windows)]
mod winmm {
    use super::*;

    const WAVE_FORMAT_PCM: u16 = 1;
    /// Whatever Windows has as the default, which it moves the sound over to by itself when that changes.
    const WAVE_MAPPER: u32 = u32::MAX;
    const WHDR_DONE: u32 = 1;
    /// A buffer lasts 12 ms, so one that isn't back by now never will be.
    const LOST: Duration = Duration::from_millis(500);
    const COUNT_EVERY: Duration = Duration::from_millis(2000);

    #[repr(C)]
    struct WaveFormatEx {
        w_format_tag: u16,
        n_channels: u16,
        n_samples_per_sec: u32,
        n_avg_bytes_per_sec: u32,
        n_block_align: u16,
        w_bits_per_sample: u16,
        cb_size: u16,
    }

    #[repr(C)]
    struct WaveHdr {
        lp_data: *mut i16,
        dw_buffer_length: u32,
        dw_bytes_recorded: u32,
        dw_user: usize,
        dw_flags: u32,
        dw_loops: u32,
        lp_next: *mut WaveHdr,
        reserved: usize,
    }

    #[link(name = "winmm")]
    extern "system" {
        fn waveOutGetNumDevs() -> u32;
        fn waveOutOpen(phwo: *mut isize, u_device_id: u32, pwfx: *const WaveFormatEx, dw_callback: usize, dw_instance: usize, fdw_open: u32) -> u32;
        fn waveOutPrepareHeader(hwo: isize, pwh: *mut WaveHdr, cbwh: u32) -> u32;
        fn waveOutWrite(hwo: isize, pwh: *mut WaveHdr, cbwh: u32) -> u32;
        fn waveOutUnprepareHeader(hwo: isize, pwh: *mut WaveHdr, cbwh: u32) -> u32;
        fn waveOutReset(hwo: isize) -> u32;
        fn waveOutClose(hwo: isize) -> u32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentThread() -> isize;
        fn SetThreadPriority(thread: isize, priority: i32) -> i32;
    }

    const HEADER: u32 = std::mem::size_of::<WaveHdr>() as u32;

    struct Buffer {
        header: WaveHdr,
        pcm: [i16; BUF_FRAMES * 2],
    }

    pub(in crate::sound) struct WaveOut {
        out: isize,
        /// Windows writes to these whenever it likes, so they're only ever reached through pointers.
        buffers: Vec<*mut Buffer>,
        next: usize,
        opened: Instant,
        sent: u32,
        last_back: Instant,
        devices: u32,
        counted: Instant,
    }

    impl Speaker for WaveOut {
        fn open() -> Option<Self> {
            // SAFETY: plain calls into Windows. The format outlives the call, and the buffers live until they're handed back.
            unsafe {
                // with every core busy with the game, or with a build, the sound was the first to go without
                const HIGHEST: i32 = 2;
                SetThreadPriority(GetCurrentThread(), HIGHEST);
                let devices = waveOutGetNumDevs();
                if devices == 0 {
                    return None;
                }
                let format = WaveFormatEx {
                    w_format_tag: WAVE_FORMAT_PCM,
                    n_channels: 2,
                    n_samples_per_sec: SAMPLE_RATE as u32,
                    n_avg_bytes_per_sec: SAMPLE_RATE as u32 * 4,
                    n_block_align: 4,
                    w_bits_per_sample: 16,
                    cb_size: 0,
                };
                let mut out = 0;
                if waveOutOpen(&mut out, WAVE_MAPPER, &format, 0, 0, 0) != 0 || out == 0 {
                    return None;
                }
                let now = Instant::now();
                let mut this = Self { out, buffers: Vec::new(), next: 0, opened: now, sent: 0, last_back: now, devices, counted: now };
                for _ in 0..BUF_COUNT {
                    let header = WaveHdr {
                        lp_data: std::ptr::null_mut(),
                        dw_buffer_length: (BUF_FRAMES * 4) as u32,
                        dw_bytes_recorded: 0,
                        dw_user: 0,
                        dw_flags: 0,
                        dw_loops: 0,
                        lp_next: std::ptr::null_mut(),
                        reserved: 0,
                    };
                    let buffer = Box::into_raw(Box::new(Buffer { header, pcm: [0; BUF_FRAMES * 2] }));
                    (*buffer).header.lp_data = std::ptr::addr_of_mut!((*buffer).pcm).cast();
                    this.buffers.push(buffer);
                    if waveOutPrepareHeader(out, std::ptr::addr_of_mut!((*buffer).header), HEADER) != 0 {
                        return None;
                    }
                    // nothing's in it yet, so it's as good as played
                    (*buffer).header.dw_flags |= WHDR_DONE;
                }
                Some(this)
            }
        }

        fn has_room(&mut self) -> Result<bool, Gone> {
            // SAFETY: the buffer is alive for as long as `self` is.
            let back = unsafe { std::ptr::read_volatile(std::ptr::addr_of!((*self.buffers[self.next]).header.dw_flags)) } & WHDR_DONE != 0;
            if self.counted.elapsed() > COUNT_EVERY {
                self.counted = Instant::now();
                // SAFETY: takes nothing and touches nothing of ours.
                if unsafe { waveOutGetNumDevs() } != self.devices {
                    return Err(Gone);
                }
            }
            if back {
                self.last_back = Instant::now();
                // one that hands everything straight back isn't playing it
                let played = self.sent as f32 * BUF_FRAMES as f32 / SAMPLE_RATE;
                return if played > self.opened.elapsed().as_secs_f32() + 1.0 { Err(Gone) } else { Ok(true) };
            }
            if self.last_back.elapsed() > LOST { Err(Gone) } else { Ok(false) }
        }

        fn send(&mut self, pcm: &[i16; BUF_FRAMES * 2]) -> Result<(), Gone> {
            let buffer = self.buffers[self.next];
            self.next = (self.next + 1) % BUF_COUNT;
            self.sent += 1;
            // SAFETY: `has_room` said Windows is done with this one.
            let wrong = unsafe {
                (*buffer).pcm = *pcm;
                waveOutWrite(self.out, std::ptr::addr_of_mut!((*buffer).header), HEADER)
            };
            if wrong == 0 { Ok(()) } else { Err(Gone) }
        }
    }

    impl Drop for WaveOut {
        fn drop(&mut self) {
            // what's still to come out is let out, unless there's nothing left to let it out of
            let begun = Instant::now();
            // SAFETY: the buffers are only let go of once Windows says it's done with them, and kept for good if it never does.
            unsafe {
                let waiting = |b: &*mut Buffer| std::ptr::read_volatile(std::ptr::addr_of!((**b).header.dw_flags)) & WHDR_DONE == 0;
                while self.last_back.elapsed() < LOST && begun.elapsed() < Duration::from_millis(80) && self.buffers.iter().any(waiting) {
                    thread::sleep(Duration::from_millis(2));
                }
                waveOutReset(self.out);
                for &buffer in &self.buffers {
                    if waveOutUnprepareHeader(self.out, std::ptr::addr_of_mut!((*buffer).header), HEADER) == 0 {
                        drop(Box::from_raw(buffer));
                    }
                }
                waveOutClose(self.out);
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Only by hand, since it takes hold of the real speakers, though nothing but silence goes to them.
        #[test]
        #[ignore]
        fn windows_plays_silence_at_the_right_speed() {
            let Some(mut out) = WaveOut::open() else { panic!("nothing to play it on") };
            let begun = Instant::now();
            let mut slowest_call = Duration::ZERO;
            while begun.elapsed() < Duration::from_secs(3) {
                let asked = Instant::now();
                let room = out.has_room();
                slowest_call = slowest_call.max(asked.elapsed());
                match room {
                    Ok(true) => assert!(out.send(&[0; BUF_FRAMES * 2]).is_ok()),
                    Ok(false) => thread::sleep(Duration::from_millis(2)),
                    Err(Gone) => panic!("lost it after {:?}", begun.elapsed()),
                }
            }
            let played = out.sent as f32 * BUF_FRAMES as f32 / SAMPLE_RATE;
            println!("{played:.2} s played in 3 s, {} devices, longest call {slowest_call:?}", out.devices);
            assert!((played - 3.0).abs() < 0.15, "{played} s played in 3");
        }

        /// By hand too, and with nothing asked for: the thread, the speakers and letting go of them again.
        #[test]
        #[ignore]
        fn the_game_lets_go_of_the_speakers_when_it_closes() {
            let engine = SoundEngine::aloud();
            thread::sleep(Duration::from_millis(500));
            assert!(engine.thread.as_ref().is_some_and(|t| !t.is_finished()));
            let begun = Instant::now();
            drop(engine);
            println!("let go in {:?}", begun.elapsed());
            assert!(begun.elapsed() < Duration::from_millis(400));
        }
    }
}
