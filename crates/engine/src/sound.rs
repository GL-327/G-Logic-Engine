//! Everything that's heard: made in code, placed in the world, and mixed on a thread of its own.

mod limiter;
mod speakers;
mod voices;

use glam::Vec3;
use limiter::Limiter;
use speakers::keep_playing;
use std::f32::consts::{FRAC_PI_4, PI, TAU};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use voices::{kind_duration, synthesize_car, synthesize_voice};

const SAMPLE_RATE: f32 = 44_100.0;
const BUF_FRAMES: usize = 512;
const BUF_COUNT: usize = 4;
const MAX_VOICES: usize = 48;
const MAX_CARS: usize = 16;
/// Most sounds kept for the mixer between two buffers of its own. A wall coming down asks for hundreds.
const MOST_ASKED: usize = 512;
/// How loud it is to begin with, out of 1: full scale is as loud as the headset goes, and a blast gets there.
const VOLUME: f32 = 0.7;
/// How long anything cut short takes to go quiet, and the sound to go off or on, s. Any quicker clicks.
const FADE: f32 = 0.008;
/// m/s, in air at 20 degrees.
const SPEED_OF_SOUND: f32 = 343.0;

#[derive(Clone, Copy, Debug)]
pub enum SoundKind {
    Gunshot { caliber: f32 },
    BulletImpact { hard: bool },
    Ricochet,
    BladeSwing { weight: f32 },
    BladeCut,
    FleshHit,
    BladeClang,
    BoneSnap,
    GlassBreak { pane_size: f32 },
    MasonryBreak { mass: f32 },
    Explosion { kg_tnt: f32 },
    Footstep { hard: bool },
    /// Something knocked against something else; `hard` is metal, stone or glass rather than wood or plastic.
    Impact { hard: bool },
    PainVocal { pitch: f32, severe: bool },
    SlashCrisp,
    WorldSlash,
    MalevolentDomain,
    BlueHum,
    RedCharge,
    RedBlast,
    HollowPurple,
    InfiniteVoid,
}

impl SoundKind {
    /// How loud it is close to, against full scale, for a volume of 1. A real gunshot is ten thousand times the pressure of a
    /// footstep, which no headset has room for and no ear should have to take: this keeps the order and squeezes the gaps,
    /// and what's over full scale turns the rest down while it lasts.
    fn loudness(self) -> f32 {
        match self {
            SoundKind::Gunshot { .. } => 3.0,
            SoundKind::Explosion { .. } => 4.0,
            SoundKind::GlassBreak { .. } | SoundKind::MasonryBreak { .. } => 0.9,
            SoundKind::BulletImpact { .. } | SoundKind::Ricochet => 0.6,
            SoundKind::BladeClang | SoundKind::PainVocal { .. } => 0.5,
            SoundKind::BoneSnap | SoundKind::FleshHit | SoundKind::Impact { .. } => 0.35,
            SoundKind::BladeCut => 0.3,
            SoundKind::BladeSwing { .. } => 0.25,
            SoundKind::Footstep { .. } => 0.14,
            SoundKind::SlashCrisp | SoundKind::BlueHum | SoundKind::RedCharge => 0.4,
            SoundKind::WorldSlash | SoundKind::MalevolentDomain | SoundKind::RedBlast | SoundKind::HollowPurple | SoundKind::InfiniteVoid => 0.9,
        }
    }
}

#[derive(Clone, Copy)]
struct Listener {
    pos: Vec3,
    right: Vec3,
    forward: Vec3,
}

impl Default for Listener {
    fn default() -> Self {
        Self { pos: Vec3::ZERO, right: Vec3::X, forward: Vec3::NEG_Z }
    }
}

struct Voice {
    kind: SoundKind,
    pos: Vec3,
    volume: f32,
    /// Below zero while it's still on its way here.
    t: f32,
    duration: f32,
    /// When it's over: its own length, or sooner if it's made way for something louder.
    ends: f32,
    pitch: f32,
    seed: u32,
    rng: u32,
    phases: [f32; 6],
    state: [f32; 6],
    lp: [f32; 2],
    /// What each ear had of it at the end of the last buffer, if there's been one.
    gain: Option<[f32; 2]>,
}

impl Voice {
    /// How much of it there still is to hear.
    fn worth(&self, listener: Listener) -> f32 {
        let (left, right, _) = spatial_gains(listener, self.pos);
        (left + right) * self.volume * (1.0 - self.t.max(0.0) / self.ends.max(1e-3)).max(0.0)
    }
}

struct CarVoice {
    id: usize,
    pos: Vec3,
    rpm: f32,
    load: f32,
    slip: f32,
    speed: f32,
    stale: f32,
    phase_eng: f32,
    phase_sq1: f32,
    phase_sq2: f32,
    rng: u32,
    bp: [f32; 4],
    lp: [f32; 2],
    gain: [f32; 2],
}

impl CarVoice {
    fn new(car: CarAsked) -> Self {
        let CarAsked { id, pos, rpm, load, slip, speed } = car;
        Self { id, pos, rpm, load, slip, speed, stale: 0.0, phase_eng: 0.0, phase_sq1: 0.0, phase_sq2: 0.0, rng: (id as u32).wrapping_add(0x41C6_4E6D) | 1, bp: [0.0; 4], lp: [0.0; 2], gain: [0.0; 2] }
    }
}

#[derive(Clone, Copy)]
struct CarAsked {
    id: usize,
    pos: Vec3,
    rpm: f32,
    load: f32,
    slip: f32,
    speed: f32,
}

/// What the game wants heard, left for the mixer to pick up. Neither ever waits for more than the other's few moves.
struct Asked {
    sounds: Vec<(SoundKind, Vec3, f32)>,
    cars: Vec<CarAsked>,
    listener: Listener,
    muted: bool,
    volume: f32,
}

impl Default for Asked {
    fn default() -> Self {
        Self { sounds: Vec::new(), cars: Vec::new(), listener: Listener::default(), muted: false, volume: VOLUME }
    }
}

struct Mixer {
    listener: Listener,
    voices: Vec<Voice>,
    cars: Vec<CarVoice>,
    /// How far up it's turned, and is on its way to being.
    turned: f32,
    turning: f32,
    limiter: Limiter,
    seq: u32,
    /// New voices that may still start before the mixer refills it; a shattering wall asks for hundreds.
    budget: f32,
    sounds: Vec<(SoundKind, Vec3, f32)>,
}

/// Most voices that can start in a burst, and how many are earned back per second (about five a frame at 60 Hz).
const BURST_VOICES: f32 = 8.0;
const VOICES_PER_SECOND: f32 = 300.0;
/// Quietest a sound may be at the listener and still be started, as a share of full scale: a footstep is gone by about
/// 250 m. A choice, not a measurement.
const QUIETEST: f32 = 0.001;

impl Default for Mixer {
    fn default() -> Self {
        let turned = VOLUME * VOLUME;
        Self { listener: Listener::default(), voices: Vec::with_capacity(MAX_VOICES * 2), cars: Vec::new(), turned, turning: turned, limiter: Limiter::default(), seq: 1, budget: BURST_VOICES, sounds: Vec::new() }
    }
}

impl Mixer {
    /// Picks up what's been asked for since the last time.
    fn take(&mut self, asked: &Mutex<Asked>) {
        let Ok(mut asked) = asked.lock() else { return };
        self.listener = asked.listener;
        // what's twice as far round sounds twice as loud, near enough
        self.turning = if asked.muted { 0.0 } else { asked.volume * asked.volume };
        std::mem::swap(&mut self.sounds, &mut asked.sounds);
        for car in asked.cars.drain(..) {
            if let Some(voice) = self.cars.iter_mut().find(|c| c.id == car.id) {
                (voice.pos, voice.rpm, voice.load, voice.slip, voice.speed, voice.stale) = (car.pos, car.rpm, car.load, car.slip, car.speed, 0.0);
            } else if self.cars.len() < MAX_CARS {
                self.cars.push(CarVoice::new(car));
            }
        }
        drop(asked);
        // the loudest first, since there may not be room for them all
        let mut sounds = std::mem::take(&mut self.sounds);
        let heard = |&(kind, pos, volume): &(SoundKind, Vec3, f32)| {
            let (left, right, _) = spatial_gains(self.listener, pos);
            (left + right) * volume * kind.loudness()
        };
        sounds.sort_by(|a, b| heard(b).total_cmp(&heard(a)));
        for (kind, pos, volume) in sounds.drain(..) {
            self.start(kind, pos, volume);
        }
        self.sounds = sounds;
    }

    fn start(&mut self, kind: SoundKind, pos: Vec3, volume: f32) {
        // what can't be heard isn't worth a voice
        let volume = volume.clamp(0.0, 4.0) * kind.loudness();
        let (left, right, _) = spatial_gains(self.listener, pos);
        let heard = (left + right) * volume;
        if heard.is_nan() || heard < QUIETEST {
            return;
        }
        // a blast is never the one dropped
        if !matches!(kind, SoundKind::Explosion { .. }) {
            if self.budget < 1.0 {
                return;
            }
            self.budget -= 1.0;
        }
        let playing = || self.voices.iter().enumerate().filter(|(_, v)| v.ends >= v.duration);
        if playing().count() >= MAX_VOICES {
            let Some((quietest, worth)) = playing().map(|(k, v)| (k, v.worth(self.listener))).min_by(|a, b| a.1.total_cmp(&b.1)) else { return };
            if worth > heard {
                return;
            }
            let voice = &mut self.voices[quietest];
            voice.ends = (voice.t + FADE).min(voice.duration - 1e-4);
        }
        self.seq = self.seq.wrapping_mul(1664525).wrapping_add(1013904223);
        let seed = self.seq | 1;
        let jitter = (((seed >> 16) & 0xFF) as f32 / 255.0 - 0.5) * 0.06;
        let duration = kind_duration(kind);
        self.voices.push(Voice {
            kind,
            pos,
            volume,
            t: -pos.distance(self.listener.pos) / SPEED_OF_SOUND,
            duration,
            ends: duration,
            pitch: 1.0 + jitter,
            seed,
            rng: seed ^ 0x9E37_79B9,
            phases: [0.0; 6],
            state: [0.0; 6],
            lp: [0.0; 2],
            gain: None,
        });
    }

    /// Turns it all the way down, for when the game's closing.
    fn hush(&mut self) {
        self.turning = 0.0;
    }

    fn mix(&mut self, out: &mut [i16]) {
        for out in out.chunks_mut(BUF_FRAMES * 2) {
            self.mix_buffer(out);
        }
    }

    fn mix_buffer(&mut self, out: &mut [i16]) {
        let frames = out.len() / 2;
        let dt = 1.0 / SAMPLE_RATE;
        self.budget = (self.budget + frames as f32 * dt * VOICES_PER_SECOND).min(BURST_VOICES);
        if self.turned == 0.0 && self.turning == 0.0 {
            self.voices.clear();
            self.cars.clear();
            out.fill(0);
            return;
        }
        let mut mix = [[0.0f32; 2]; BUF_FRAMES];
        let mix = &mut mix[..frames];
        let listener = self.listener;

        for voice in &mut self.voices {
            let (left, right, dull) = spatial_gains(listener, voice.pos);
            let to = [left * voice.volume, right * voice.volume];
            let from = voice.gain.replace(to).unwrap_or(to);
            for (f, out) in mix.iter_mut().enumerate() {
                if voice.t >= voice.ends {
                    break;
                }
                if voice.t >= 0.0 {
                    let sample = synthesize_voice(voice, dt) * ((voice.ends - voice.t) / FADE).min(1.0);
                    let along = f as f32 / frames as f32;
                    for ear in 0..2 {
                        voice.lp[ear] += (sample - voice.lp[ear]) * dull;
                        out[ear] += voice.lp[ear] * (from[ear] + (to[ear] - from[ear]) * along);
                    }
                }
                voice.t += dt;
            }
        }
        self.voices.retain(|v| v.t < v.ends);

        for car in &mut self.cars {
            car.stale += frames as f32 * dt;
            let running = car.rpm >= 100.0 || car.speed >= 0.5;
            let fade = if running { (1.0 - car.stale / 0.3).max(0.0) * 0.45 } else { 0.0 };
            let (left, right, dull) = spatial_gains(listener, car.pos);
            let (from, to) = (car.gain, [left * fade, right * fade]);
            car.gain = to;
            if from[0] + from[1] + to[0] + to[1] < 1e-4 {
                continue;
            }
            for (f, out) in mix.iter_mut().enumerate() {
                let sample = synthesize_car(car, dt);
                let along = f as f32 / frames as f32;
                for ear in 0..2 {
                    car.lp[ear] += (sample - car.lp[ear]) * dull;
                    out[ear] += car.lp[ear] * (from[ear] + (to[ear] - from[ear]) * along);
                }
            }
        }
        self.cars.retain(|c| c.stale <= 0.3);

        for (out, sample) in out.as_chunks_mut::<2>().0.iter_mut().zip(mix) {
            let step = dt / FADE;
            self.turned += (self.turning - self.turned).clamp(-step, step);
            for (out, heard) in out.iter_mut().zip(self.limiter.pass(*sample)) {
                *out = (heard * self.turned * 32767.0) as i16;
            }
        }
    }
}

/// How much of something each ear gets, and how fast the filter over it follows, which is how dull it's got on the way.
fn spatial_gains(listener: Listener, pos: Vec3) -> (f32, f32, f32) {
    let delta = pos - listener.pos;
    let dist = delta.length();
    // half as loud for every doubling, from a couple of metres out
    let atten = 2.0 / (2.0 + dist);
    let dir = if dist > 0.05 { delta / dist } else { Vec3::ZERO };
    let pan = dir.dot(listener.right).clamp(-1.0, 1.0);
    let angle = (pan + 1.0) * FRAC_PI_4;
    let rear = if dir.dot(listener.forward) < 0.0 { 0.85 } else { 1.0 };
    let cutoff = (18_000.0 / (1.0 + dist * 0.02)).clamp(700.0, 18_000.0);
    let dull = 1.0 - (-TAU * cutoff / SAMPLE_RATE).exp();
    (atten * angle.cos() * rear, atten * angle.sin() * rear, dull)
}

/// What would have been heard, mixed as the game goes along and written out as a WAV at the end.
struct Recording {
    path: PathBuf,
    mixer: Mixer,
    pcm: Vec<i16>,
    owed: f32,
}

impl Recording {
    fn write(&self) -> std::io::Result<()> {
        let bytes = self.pcm.len() as u32 * 2;
        let rate = SAMPLE_RATE as u32;
        let mut wav = Vec::with_capacity(bytes as usize + 44);
        wav.extend(b"RIFF");
        wav.extend((36 + bytes).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend([1u16, 2].iter().flat_map(|v| v.to_le_bytes()));
        wav.extend([rate, rate * 4].iter().flat_map(|v| v.to_le_bytes()));
        wav.extend([4u16, 16].iter().flat_map(|v| v.to_le_bytes()));
        wav.extend(b"data");
        wav.extend(bytes.to_le_bytes());
        wav.extend(self.pcm.iter().flat_map(|v| v.to_le_bytes()));
        std::fs::write(&self.path, wav)
    }
}

pub struct SoundEngine {
    asked: Arc<Mutex<Asked>>,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    file: Option<Mutex<Recording>>,
}

impl SoundEngine {
    /// Out of the speakers. The only way there: whatever nobody's playing mustn't be given one.
    pub(crate) fn aloud() -> Self {
        let (asked, running) = (Arc::<Mutex<Asked>>::default(), Arc::new(AtomicBool::new(true)));
        #[cfg(windows)]
        let thread = {
            let (asked, running) = (asked.clone(), running.clone());
            Some(thread::spawn(move || keep_playing::<speakers::WaveOut>(&asked, &running, speakers::TRY_AGAIN)))
        };
        #[cfg(not(windows))]
        let thread = None;
        Self { asked, running, thread, file: None }
    }

    /// Into a file instead, at the game's own pace, for `advance` to be called with each frame.
    pub(crate) fn to_file(path: PathBuf) -> Self {
        let recording = Recording { path, mixer: Mixer::default(), pcm: Vec::new(), owed: 0.0 };
        Self { asked: Arc::default(), running: Arc::new(AtomicBool::new(true)), thread: None, file: Some(Mutex::new(recording)) }
    }

    pub(crate) fn advance(&self, seconds: f32) {
        let Some(Ok(mut file)) = self.file.as_ref().map(Mutex::lock) else { return };
        file.owed += seconds * SAMPLE_RATE;
        let Recording { mixer, pcm, owed, .. } = &mut *file;
        mixer.take(&self.asked);
        let (had, frames) = (pcm.len(), *owed as usize);
        *owed -= frames as f32;
        pcm.resize(had + frames * 2, 0);
        mixer.mix(&mut pcm[had..]);
    }

    fn asked<T>(&self, with: impl FnOnce(&mut Asked) -> T) -> Option<T> {
        self.asked.lock().ok().map(|mut asked| with(&mut asked))
    }

    pub fn set_listener(&self, pos: Vec3, right: Vec3, forward: Vec3) {
        let listener = Listener { pos, right: right.normalize_or(Vec3::X), forward: forward.normalize_or(Vec3::NEG_Z) };
        self.asked(|asked| asked.listener = listener);
    }

    pub fn set_muted(&self, muted: bool) {
        self.asked(|asked| asked.muted = muted);
    }

    pub fn is_muted(&self) -> bool {
        self.asked(|asked| asked.muted).unwrap_or(true)
    }

    /// How far up it's turned, from 0 to 1.
    pub fn volume(&self) -> f32 {
        self.asked(|asked| asked.volume).unwrap_or(0.0)
    }

    pub fn set_volume(&self, volume: f32) {
        self.asked(|asked| asked.volume = volume.clamp(0.0, 1.0));
    }

    pub fn play(&self, kind: SoundKind, pos: Vec3, volume: f32) {
        self.asked(|asked| {
            if !asked.muted && asked.sounds.len() < MOST_ASKED {
                asked.sounds.push((kind, pos, volume));
            }
        });
    }

    pub fn update_car(&self, id: usize, pos: Vec3, rpm: f32, load: f32, slip: f32, speed: f32) {
        let car = CarAsked { id, pos, rpm: rpm.max(0.0), load: load.clamp(0.0, 1.0), slip: slip.max(0.0), speed: speed.max(0.0) };
        self.asked(|asked| match asked.cars.iter_mut().find(|c| c.id == id) {
            Some(before) => *before = car,
            None => asked.cars.push(car),
        });
    }
}

#[cfg(test)]
impl SoundEngine {
    /// An engine with no device behind it, for tests to see what was asked for.
    pub(crate) fn silent() -> Self {
        Self { asked: Arc::default(), running: Arc::new(AtomicBool::new(true)), thread: None, file: None }
    }

    /// Names of the sounds asked for, as `Debug` prints them up to the first space or brace.
    pub(crate) fn heard(&self) -> Vec<String> {
        let asked = self.asked.lock().unwrap();
        asked.sounds.iter().map(|(kind, ..)| format!("{kind:?}").split([' ', '{']).next().unwrap().to_string()).collect()
    }
}

impl Drop for SoundEngine {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            // a driver whose headset has just gone can keep hold of it, and the game's closing either way
            let begun = Instant::now();
            while !thread.is_finished() && begun.elapsed() < Duration::from_millis(500) {
                thread::sleep(Duration::from_millis(2));
            }
            if thread.is_finished() {
                let _ = thread.join();
            }
        }
        if let Some(Ok(file)) = self.file.as_ref().map(Mutex::lock) {
            if let Err(fault) = file.write() {
                eprintln!("cannot write {}: {fault}", file.path.display());
            }
        }
    }
}

/// Where a run's sound goes. Several run by themselves on this PC all day, and it's never to be out of the speakers of whoever's
/// sitting at it, so only a game that says somebody's playing it gets those.
#[derive(Debug, PartialEq)]
pub(crate) enum Output {
    Speakers,
    File(PathBuf),
    Nowhere,
}

/// `file` is what `GLENGINE_SOUND` is set to: where to write the sound instead of playing it.
pub(crate) fn output(played: bool, hidden: bool, file: Option<PathBuf>) -> Output {
    match file {
        Some(file) => Output::File(file),
        None if played && !hidden && cfg!(windows) && !cfg!(test) => Output::Speakers,
        None => Output::Nowhere,
    }
}

#[cfg(test)]
mod tests {
    use super::speakers::{Gone, Speaker};
    use super::*;
    use std::sync::atomic::AtomicU32;

    fn mix(mixer: &mut Mixer, frames: usize) -> Vec<i16> {
        let mut out = vec![0i16; frames * 2];
        mixer.mix(&mut out);
        out
    }

    /// Turned all the way up, which is where it could clip.
    fn full() -> Mixer {
        Mixer { turned: 1.0, turning: 1.0, ..Mixer::default() }
    }

    fn peak(out: &[i16]) -> i32 {
        out.iter().map(|&s| (s as i32).abs()).max().unwrap()
    }

    fn car(rpm: f32, load: f32, slip: f32, speed: f32) -> CarVoice {
        CarVoice::new(CarAsked { id: 0, pos: Vec3::new(0.0, 0.0, -3.0), rpm, load, slip, speed })
    }

    fn all_kinds() -> Vec<SoundKind> {
        vec![
            SoundKind::Gunshot { caliber: 0.009 },
            SoundKind::Gunshot { caliber: 0.0127 },
            SoundKind::BulletImpact { hard: true },
            SoundKind::BulletImpact { hard: false },
            SoundKind::Ricochet,
            SoundKind::BladeSwing { weight: 1.2 },
            SoundKind::BladeCut,
            SoundKind::FleshHit,
            SoundKind::BladeClang,
            SoundKind::BoneSnap,
            SoundKind::GlassBreak { pane_size: 1.0 },
            SoundKind::MasonryBreak { mass: 8.0 },
            SoundKind::Explosion { kg_tnt: 2.0 },
            SoundKind::Footstep { hard: true },
            SoundKind::Footstep { hard: false },
            SoundKind::Impact { hard: true },
            SoundKind::Impact { hard: false },
            SoundKind::PainVocal { pitch: 1.0, severe: true },
            SoundKind::SlashCrisp,
            SoundKind::WorldSlash,
            SoundKind::MalevolentDomain,
            SoundKind::BlueHum,
            SoundKind::RedCharge,
            SoundKind::RedBlast,
            SoundKind::HollowPurple,
            SoundKind::InfiniteVoid,
        ]
    }

    /// Every sound mixed alone for its whole length, a metre and a half away: it has to be heard, and stay under full scale.
    #[test]
    fn every_sound_is_audible_and_unclipped() {
        for kind in all_kinds() {
            let mut mixer = full();
            mixer.start(kind, Vec3::new(0.5, 0.0, -1.5), 1.0);
            assert_eq!(mixer.voices.len(), 1, "{kind:?} didn't start");
            let out = mix(&mut mixer, (kind_duration(kind) * SAMPLE_RATE) as usize + 1024);
            assert!(peak(&out) > 400, "{kind:?} is inaudible, peak {}", peak(&out));
            assert!(peak(&out) <= (limiter::CEILING * 32_767.0) as i32 + 1, "{kind:?} clips");
            assert!(mixer.voices.is_empty(), "{kind:?} never ended");
        }
    }

    #[test]
    fn everything_at_once_at_its_loudest_does_not_clip() {
        let mut mixer = full();
        for (i, kind) in all_kinds().into_iter().enumerate() {
            mixer.budget = BURST_VOICES;
            mixer.start(kind, Vec3::new(i as f32 * 0.3 - 3.0, 0.0, -2.0), 4.0);
        }
        mixer.cars.push(car(6000.0, 1.0, 1.0, 40.0));
        let out = mix(&mut mixer, 44_100);
        assert!(peak(&out) > 20_000 && peak(&out) <= (limiter::CEILING * 32_767.0) as i32 + 1, "peak {}", peak(&out));
    }

    #[test]
    fn a_shot_is_far_louder_than_a_footstep() {
        let loudest = |kind, volume| {
            let mut mixer = full();
            mixer.start(kind, Vec3::new(0.0, 0.0, -1.0), volume);
            peak(&mix(&mut mixer, 22_050)) as f32
        };
        let (shot, step) = (loudest(SoundKind::Gunshot { caliber: 0.009 }, 1.0), loudest(SoundKind::Footstep { hard: true }, 0.4));
        assert!(shot > step * 12.0, "a shot at {shot} and a step at {step}");
    }

    /// The step between one sample and the next, in a sound with no edges of its own.
    fn sharpest(out: &[i16]) -> i32 {
        out.as_chunks::<2>().0.windows(2).map(|w| (w[1][0] as i32 - w[0][0] as i32).abs()).max().unwrap()
    }

    #[test]
    fn muting_and_moving_and_making_way_do_not_click() {
        let hum = || {
            let mut mixer = full();
            mixer.start(SoundKind::BlueHum, Vec3::new(0.0, 0.0, -1.0), 1.0);
            mix(&mut mixer, 6000);
            mixer
        };
        let smooth = sharpest(&mix(&mut hum(), 4096));
        let mut muted = hum();
        muted.hush();
        let out = mix(&mut muted, 4096);
        assert!(sharpest(&out) < smooth * 2, "muted: {} against {smooth}", sharpest(&out));
        assert!(out[out.len() - 100..].iter().all(|&s| s == 0) && muted.voices.is_empty());
        let mut moved = hum();
        moved.listener.pos = Vec3::new(6.0, 0.0, 0.0);
        assert!(sharpest(&mix(&mut moved, 4096)) < smooth * 2);
        let mut crowded = hum();
        while crowded.voices.len() < MAX_VOICES {
            crowded.budget = BURST_VOICES;
            crowded.start(SoundKind::InfiniteVoid, Vec3::new(0.0, 0.0, -300.0), 4.0);
        }
        crowded.voices[0].volume = 1e-3;
        crowded.budget = BURST_VOICES;
        crowded.start(SoundKind::Explosion { kg_tnt: 1.0 }, Vec3::new(0.0, 0.0, -300.0), 1.0);
        assert!(crowded.voices[0].ends < crowded.voices[0].duration, "the quietest didn't make way");
        mix(&mut crowded, 1024);
        assert_eq!(crowded.voices.len(), MAX_VOICES);
    }

    #[test]
    fn a_car_is_heard_while_it_is_being_updated_and_fades_after() {
        let mut mixer = full();
        mixer.cars.push(car(3000.0, 0.5, 0.0, 15.0));
        assert!(peak(&mix(&mut mixer, 1024)) > 500);
        let out = mix(&mut mixer, 44_100 / 2);
        assert!(out.iter().skip(out.len() - 100).all(|&s| s == 0));
        assert!(mixer.cars.is_empty());
    }

    #[test]
    fn the_left_ear_hears_what_is_on_the_left_more() {
        let mut mixer = full();
        mixer.start(SoundKind::Impact { hard: true }, Vec3::new(-4.0, 0.0, 0.0), 1.0);
        let (left, right) = mix(&mut mixer, 4096).chunks(2).fold((0i64, 0i64), |(l, r), f| (l + (f[0] as i64).abs(), r + (f[1] as i64).abs()));
        assert!(left > right * 3, "left {left}, right {right}");
    }

    #[test]
    fn what_is_far_off_is_heard_late() {
        let mut mixer = full();
        mixer.start(SoundKind::Explosion { kg_tnt: 5.0 }, Vec3::new(0.0, 0.0, -343.0), 2.0);
        let out = mix(&mut mixer, 88_200);
        let first = out.chunks(2).position(|f| f[0].abs() > 30).unwrap() as f32 / SAMPLE_RATE;
        assert!((first - 1.0).abs() < 0.05, "heard after {first} s");
    }

    #[test]
    fn a_burst_of_requests_starts_only_a_handful_and_never_loses_a_blast() {
        let mut mixer = Mixer::default();
        let asked = Mutex::new(Asked::default());
        asked.lock().unwrap().sounds = vec![(SoundKind::BoneSnap, Vec3::ZERO, 1.0); 200];
        asked.lock().unwrap().sounds.push((SoundKind::Explosion { kg_tnt: 1.0 }, Vec3::ZERO, 1.0));
        mixer.take(&asked);
        assert_eq!(mixer.voices.len(), BURST_VOICES as usize + 1);
        mix(&mut mixer, 735);
        let before = mixer.voices.len();
        asked.lock().unwrap().sounds = vec![(SoundKind::BoneSnap, Vec3::ZERO, 1.0); 200];
        mixer.take(&asked);
        assert!(mixer.voices.len() - before <= 6, "{} started in one frame", mixer.voices.len() - before);
    }

    #[test]
    fn what_is_too_far_or_too_quiet_to_hear_is_not_started() {
        let mut mixer = Mixer::default();
        mixer.start(SoundKind::Footstep { hard: true }, Vec3::new(0.0, 0.0, 5_000.0), 1.0);
        mixer.start(SoundKind::Impact { hard: true }, Vec3::ZERO, 0.0005);
        mixer.start(SoundKind::Impact { hard: true }, Vec3::ZERO, f32::NAN);
        assert!(mixer.voices.is_empty());
        let engine = SoundEngine::silent();
        engine.set_muted(true);
        engine.play(SoundKind::Explosion { kg_tnt: 1.0 }, Vec3::ZERO, 1.0);
        assert!(engine.heard().is_empty());
    }

    /// Every way there is of running without somebody at it, tests among them.
    #[test]
    fn only_a_game_somebody_is_playing_comes_out_of_the_speakers() {
        for (played, hidden) in [(false, false), (false, true), (true, true), (true, false)] {
            assert_eq!(output(played, hidden, None), Output::Nowhere);
            assert_eq!(output(played, hidden, Some("a.wav".into())), Output::File("a.wav".into()));
        }
    }

    /// A headset that's unplugged after ten buffers, isn't there the next two times it's looked for, and then is.
    #[test]
    fn a_headset_that_drops_out_is_heard_again_when_it_is_back() {
        static OPENED: AtomicU32 = AtomicU32::new(0);
        static HEARD: AtomicU32 = AtomicU32::new(0);
        struct Headset(u32);
        impl Speaker for Headset {
            fn open() -> Option<Self> {
                let before = OPENED.fetch_add(1, Ordering::Relaxed);
                (before != 1 && before != 2).then_some(Self(if before == 0 { 10 } else { u32::MAX }))
            }
            fn has_room(&mut self) -> Result<bool, Gone> {
                thread::sleep(Duration::from_millis(1));
                if self.0 == 0 { Err(Gone) } else { Ok(true) }
            }
            fn send(&mut self, pcm: &[i16; BUF_FRAMES * 2]) -> Result<(), Gone> {
                self.0 -= 1;
                if OPENED.load(Ordering::Relaxed) > 3 && pcm.iter().any(|&s| s != 0) {
                    HEARD.fetch_add(1, Ordering::Relaxed);
                }
                Ok(())
            }
        }
        let engine = SoundEngine::silent();
        thread::scope(|scope| {
            scope.spawn(|| keep_playing::<Headset>(&engine.asked, &engine.running, Duration::from_millis(30)));
            let begun = Instant::now();
            while HEARD.load(Ordering::Relaxed) == 0 && begun.elapsed() < Duration::from_secs(10) {
                engine.play(SoundKind::Impact { hard: true }, Vec3::ZERO, 1.0);
                thread::sleep(Duration::from_millis(5));
            }
            engine.running.store(false, Ordering::Relaxed);
        });
        assert!(HEARD.load(Ordering::Relaxed) > 0, "nothing heard after it was back, having looked {} times", OPENED.load(Ordering::Relaxed));
        assert!(engine.asked.lock().unwrap().sounds.len() < 50, "what was asked for piled up");
    }
}
