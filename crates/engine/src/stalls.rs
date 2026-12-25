//! What the game was doing in every frame that took too long. `GLENGINE_STALLS=<file>` has a thread stop the game's own about
//! twice a millisecond and note where it is in the code; what was noted in a frame over the limit is kept, and written to the
//! file as a tree when the game quits. The rest of the program needn't know it's there, so it finds what nobody thought to time.
//! A frame that hasn't ended after some seconds is written out there and then, as `<file>.stuck`, since it may never.
//! Building with `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only` has it name the lines as well as the functions.

/// A frame at 60 a second, ms.
#[cfg(windows)]
const LIMIT: f32 = 1000.0 / 60.0;

#[cfg(not(windows))]
pub(crate) struct Stalls;

#[cfg(not(windows))]
impl Stalls {
    pub(crate) fn asked_for() -> Option<Stalls> {
        None
    }
    pub(crate) fn begin(&mut self) {}
    pub(crate) fn frame(&mut self, _at: f32, _took: f32, _window: f32) {}
    pub(crate) fn write(&mut self, _report: &str) {}
}

#[cfg(not(windows))]
pub fn memory() -> u64 {
    0
}

#[cfg(windows)]
pub use windows::memory;
#[cfg(windows)]
pub(crate) use windows::Stalls;

#[cfg(windows)]
mod windows {
    use super::LIMIT;
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::fmt::Write;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread::JoinHandle;
    use std::time::{Duration, Instant};

    const DEEPEST: usize = 96;
    /// How long a frame has to go on to be taken for one that won't end.
    const STUCK: Duration = Duration::from_secs(4);

    struct Sample {
        at: Instant,
        /// Where each call on the stack is, the innermost first.
        calls: Vec<u64>,
    }

    struct Frame {
        at: f32,
        took: f32,
        samples: Vec<Sample>,
    }

    pub(crate) struct Stalls {
        file: PathBuf,
        noted: Arc<Mutex<Vec<Sample>>>,
        slow: Vec<Frame>,
        took: Vec<f32>,
        window: f32,
        watcher: Option<JoinHandle<()>>,
        done: Arc<AtomicBool>,
    }

    impl Stalls {
        /// Starts watching the thread it's called on, if the environment asks for it.
        pub(crate) fn asked_for() -> Option<Stalls> {
            let file = std::env::var_os("GLENGINE_STALLS")?.into();
            let noted = Arc::new(Mutex::new(Vec::with_capacity(4096)));
            let (notes, thread) = (noted.clone(), unsafe { GetCurrentThreadId() });
            let done = Arc::new(AtomicBool::new(false));
            let over = done.clone();
            let stuck = PathBuf::from(std::env::var_os("GLENGINE_STALLS")?).with_extension("stuck");
            let watcher = Some(std::thread::spawn(move || watch(thread, &notes, &over, &stuck)));
            Some(Stalls { file, noted, slow: Vec::new(), took: Vec::new(), window: 0.0, watcher, done })
        }

        pub(crate) fn begin(&mut self) {
            self.noted.lock().unwrap().clear();
        }

        /// Ends a frame `at` seconds into the game that `took` so many milliseconds, not counting how long the `window` kept it:
        /// one that's hidden, as they are for these runs, takes several to be handed a picture whatever's drawn.
        pub(crate) fn frame(&mut self, at: f32, took: f32, window: f32) {
            self.took.push(took);
            self.window += window;
            let mut noted = self.noted.lock().unwrap();
            if took > LIMIT {
                self.slow.push(Frame { at, took, samples: std::mem::replace(&mut *noted, Vec::with_capacity(4096)) });
            } else {
                noted.clear();
            }
        }

        /// `report` is what the run says of itself (see `Timings::report`).
        pub(crate) fn write(&mut self, report: &str) {
            // stopped while it lets go of a library, the game would hold the lock the watcher needs to see where it is
            self.done.store(true, Ordering::Relaxed);
            if let Some(watcher) = self.watcher.take() {
                let _ = watcher.join();
            }
            if self.took.is_empty() {
                return;
            }
            self.took.sort_by(f32::total_cmp);
            let part = |share: f32| self.took[((self.took.len() - 1) as f32 * share) as usize];
            let over = |ms: f32| self.took.iter().filter(|&&took| took > ms).count();
            let mut said = format!(
                "{} frames: middle {:.1} ms, 99 in 100 under {:.1}, worst {:.1}; {} over 16.7, {} over 33, {} over 50, {} over 100; and {:.1} each for the window\n",
                self.took.len(), part(0.5), part(0.99), part(1.0), over(LIMIT), over(33.3), over(50.0), over(100.0), self.window / self.took.len() as f32
            );
            let _ = writeln!(said, "{report}");
            let mut names = Names::new();
            let mut all = Call::default();
            let mut each = String::new();
            for frame in &self.slow {
                let _ = writeln!(each, "\nat {:.2} s, {:.1} ms", frame.at, frame.took);
                let mut tree = Call::default();
                for (path, ms) in names.paths(&frame.samples) {
                    tree.add(&path, ms);
                    all.add(&path, ms);
                }
                tree.write(&mut each, 1, (frame.took * 0.05).max(1.0));
            }
            let _ = writeln!(said, "\nall of the slow frames together");
            all.write(&mut said, 1, (all.ms * 0.01).max(1.0));
            said += &each;
            if let Err(fault) = std::fs::write(&self.file, said) {
                eprintln!("couldn't write {}: {fault}", self.file.display());
            }
        }
    }

    /// How much of the PC's main memory the program's in, bytes. What it has to itself (`PrivateUsage`) isn't that: Windows counts what's
    /// on the card in it as well, which was more than the rest.
    pub fn memory() -> u64 {
        // `PROCESS_MEMORY_COUNTERS`
        #[repr(C)]
        struct Counters {
            size: u32,
            faults: u32,
            most: usize,
            working_set: usize,
            others: [usize; 6],
        }
        let mut counters = Counters { size: size_of::<Counters>() as u32, faults: 0, most: 0, working_set: 0, others: [0; 6] };
        let told = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut counters).cast(), counters.size) };
        if told == 0 { 0 } else { counters.working_set as u64 }
    }

    #[derive(Default)]
    struct Call {
        ms: f32,
        calls: HashMap<Arc<str>, Call>,
    }

    impl Call {
        fn add(&mut self, path: &[Arc<str>], ms: f32) {
            self.ms += ms;
            if let Some((first, rest)) = path.split_first() {
                self.calls.entry(first.clone()).or_default().add(rest, ms);
            }
        }

        fn write(&self, to: &mut String, depth: usize, least: f32) {
            let mut calls: Vec<_> = self.calls.iter().filter(|(_, call)| call.ms >= least).collect();
            calls.sort_by(|a, b| b.1.ms.total_cmp(&a.1.ms));
            for (name, call) in calls {
                let _ = writeln!(to, "{}{:.1} {name}", "  ".repeat(depth), call.ms);
                call.write(to, depth + 1, least);
            }
        }
    }

    /// The game's own names for places in the code, looked up once each.
    struct Names {
        process: isize,
        known: HashMap<u64, Vec<Arc<str>>>,
    }

    impl Names {
        fn new() -> Names {
            let process = unsafe { GetCurrentProcess() };
            unsafe { SymInitializeW(process, std::ptr::null(), 1) };
            Names { process, known: HashMap::new() }
        }

        /// Each sample's calls and how long it stands for, ms: the time since the one before it, so that a stretch the watcher itself
        /// missed counts.
        fn paths(&mut self, samples: &[Sample]) -> Vec<(Vec<Arc<str>>, f32)> {
            let since = |k: usize| if k == 0 { 0.5 } else { (samples[k].at - samples[k - 1].at).as_secs_f32() * 1000.0 };
            samples.iter().enumerate().map(|(k, sample)| (self.path(&sample.calls), since(k))).collect()
        }

        /// The calls of a stack that are in the game's own code, the outermost first, and the last thing they called into.
        fn path(&mut self, calls: &[u64]) -> Vec<Arc<str>> {
            let mut path = Vec::new();
            for (k, &call) in calls.iter().enumerate().rev() {
                // a call returns to the instruction after it, which can be the next line's
                let place = if k == 0 { call } else { call - 1 };
                let process = self.process;
                let names = self.known.entry(place).or_insert_with(|| names_of(process, place));
                let last = names.len() - 1;
                path.extend(names.iter().enumerate().filter(|&(n, name)| k == 0 && n == last || name.contains(".rs:")).map(|(_, name)| name.clone()));
            }
            path
        }
    }

    /// What's at a place in the code, with whatever was built into it, the outermost first.
    fn names_of(process: isize, place: u64) -> Vec<Arc<str>> {
        let mut names = Vec::new();
        unsafe {
            let inside = SymAddrIncludeInlineTrace(process, place);
            let (mut context, mut index) = (0u32, 0u32);
            if inside > 0 {
                SymQueryInlineTrace(process, place, 0, place, place, &mut context, &mut index);
            }
            for _ in 0..=inside {
                let mut symbol = Symbol { size: 88, most: 400, ..std::mem::zeroed() };
                let mut line = Line { size: size_of::<Line>() as u32, ..std::mem::zeroed() };
                let (mut past, mut past_line) = (0u64, 0u32);
                let named = SymFromInlineContextW(process, place, context, &mut past, &mut symbol) != 0;
                let lined = SymGetLineFromInlineContextW(process, place, context, 0, &mut past_line, &mut line) != 0;
                context += 1;
                let name = if named { String::from_utf16_lossy(&symbol.name[..(symbol.length as usize).min(400)]) } else { "?".into() };
                let file = if lined { file_name(line.file) } else { String::new() };
                // what's in the standard library and the crates it uses says nothing of whose work it is
                let ours = ["crates\\", "sandbox\\"].iter().any(|part| file.contains(part)) && !file.contains(".cargo");
                let short = file.rsplit('\\').next().unwrap_or_default();
                names.push(if ours { format!("{} ({short}:{})", plain(&name), line.number) } else { format!("[{}]", plain(&name)) }.into());
            }
        }
        names.reverse();
        names
    }

    /// A function's name without the types it was made for, which run to hundreds of letters.
    fn plain(name: &str) -> String {
        let (mut plain, mut deep) = (String::new(), 0);
        for letter in name.chars() {
            match letter {
                '<' => deep += 1,
                '>' => deep -= 1,
                _ if deep <= 0 => plain.push(letter),
                _ => {}
            }
        }
        plain.chars().take(90).collect()
    }

    unsafe fn file_name(mut at: *const u16) -> String {
        let mut letters = Vec::new();
        while !at.is_null() && *at != 0 && letters.len() < 400 {
            letters.push(*at);
            at = at.add(1);
        }
        String::from_utf16_lossy(&letters)
    }

    fn write_stuck(noted: &[Sample], file: &std::path::Path) {
        let mut tree = Call::default();
        Names::new().paths(noted).into_iter().for_each(|(path, ms)| tree.add(&path, ms));
        let mut said = format!("a frame that's gone on for {:.0} ms\n", tree.ms);
        tree.write(&mut said, 1, tree.ms * 0.02);
        if let Err(fault) = std::fs::write(file, said) {
            eprintln!("couldn't write {}: {fault}", file.display());
        }
    }

    fn watch(thread: u32, notes: &Mutex<Vec<Sample>>, done: &AtomicBool, stuck: &std::path::Path) {
        const SUSPEND_AND_READ: u32 = 0x0002 | 0x0008 | 0x0040;
        let thread = unsafe { OpenThread(SUSPEND_AND_READ, 0, thread) };
        if thread == 0 {
            return eprintln!("couldn't watch the game's thread");
        }
        let mut told = false;
        while !done.load(Ordering::Relaxed) {
            // nothing may be allocated while it's stopped, as it may be holding the heap's lock
            let mut calls = [0u64; DEEPEST];
            let mut depth = 0;
            unsafe {
                if SuspendThread(thread) == u32::MAX {
                    return;
                }
                let mut context = Registers { bytes: [0; 1232] };
                context.set(0x30, 0x0010_000Bu32 as u64);
                if GetThreadContext(thread, &mut context) != 0 {
                    while depth < DEEPEST && context.get(RIP) != 0 {
                        let place = context.get(RIP);
                        calls[depth] = place;
                        depth += 1;
                        let mut base = 0u64;
                        let entry = RtlLookupFunctionEntry(place, &mut base, std::ptr::null_mut());
                        if entry.is_null() {
                            // it calls nothing and keeps nothing on the stack but where it goes back to
                            let stack = context.get(RSP);
                            context.set(RIP, *(stack as *const u64));
                            context.set(RSP, stack + 8);
                        } else {
                            let (mut data, mut frame) = (std::ptr::null_mut(), 0u64);
                            RtlVirtualUnwind(0, base, place, entry, &mut context, &mut data, &mut frame, std::ptr::null_mut());
                        }
                    }
                }
                ResumeThread(thread);
            }
            let mut noted = notes.lock().unwrap();
            noted.push(Sample { at: Instant::now(), calls: calls[..depth].to_vec() });
            if !told && noted[0].at.elapsed() > STUCK {
                told = true;
                write_stuck(&noted, stuck);
            }
            drop(noted);
            std::thread::sleep(Duration::from_micros(400));
        }
    }

    const RSP: usize = 0x98;
    const RIP: usize = 0xF8;

    /// Windows' `CONTEXT` on a 64-bit PC.
    #[repr(C, align(16))]
    struct Registers {
        bytes: [u8; 1232],
    }

    impl Registers {
        fn get(&self, at: usize) -> u64 {
            u64::from_le_bytes(self.bytes[at..at + 8].try_into().unwrap())
        }
        fn set(&mut self, at: usize, value: u64) {
            self.bytes[at..at + 8].copy_from_slice(&value.to_le_bytes());
        }
    }

    /// `SYMBOL_INFOW`, with room for the name after it.
    #[repr(C)]
    struct Symbol {
        size: u32,
        kind: u32,
        reserved: [u64; 2],
        index: u32,
        bytes: u32,
        base: u64,
        flags: u32,
        value: u64,
        address: u64,
        register: u32,
        scope: u32,
        tag: u32,
        length: u32,
        most: u32,
        name: [u16; 400],
    }

    /// `IMAGEHLP_LINEW64`.
    #[repr(C)]
    struct Line {
        size: u32,
        key: *const c_void,
        number: u32,
        file: *const u16,
        address: u64,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThreadId() -> u32;
        fn GetCurrentProcess() -> isize;
        fn K32GetProcessMemoryInfo(process: isize, counters: *mut c_void, size: u32) -> i32;
        fn OpenThread(access: u32, inherit: i32, id: u32) -> isize;
        fn SuspendThread(thread: isize) -> u32;
        fn ResumeThread(thread: isize) -> u32;
        fn GetThreadContext(thread: isize, context: *mut Registers) -> i32;
        fn RtlLookupFunctionEntry(place: u64, base: *mut u64, history: *mut c_void) -> *mut c_void;
        fn RtlVirtualUnwind(kind: u32, base: u64, place: u64, entry: *mut c_void, context: *mut Registers, data: *mut *mut c_void, frame: *mut u64, pointers: *mut c_void) -> *mut c_void;
    }

    #[link(name = "dbghelp")]
    unsafe extern "system" {
        fn SymInitializeW(process: isize, search: *const u16, all: i32) -> i32;
        fn SymAddrIncludeInlineTrace(process: isize, place: u64) -> u32;
        fn SymQueryInlineTrace(process: isize, start: u64, start_context: u32, start_return: u64, place: u64, context: *mut u32, index: *mut u32) -> i32;
        fn SymFromInlineContextW(process: isize, place: u64, context: u32, past: *mut u64, symbol: *mut Symbol) -> i32;
        fn SymGetLineFromInlineContextW(process: isize, place: u64, context: u32, base: u64, past: *mut u32, line: *mut Line) -> i32;
    }
}
