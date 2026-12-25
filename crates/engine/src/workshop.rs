//! Work that takes longer than a frame has, done on a few threads of its own while the game goes on.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, Once, OnceLock};

type Job = Box<dyn FnOnce() + Send>;

/// Something being made, or made.
pub(crate) struct Later<T>(Arc<OnceLock<T>>);

impl<T> Clone for Later<T> {
    fn clone(&self) -> Self {
        Later(self.0.clone())
    }
}

impl<T> Later<T> {
    /// Something that's made already.
    pub(crate) fn made(it: T) -> Later<T> {
        Later(Arc::new(OnceLock::from(it)))
    }

    pub(crate) fn get(&self) -> Option<&T> {
        self.0.get()
    }

    /// What was made, for whoever's last to want it.
    pub(crate) fn take(self) -> Result<T, Later<T>> {
        if self.0.get().is_none() {
            return Err(self);
        }
        Arc::try_unwrap(self.0).map_err(Later).map(|made| made.into_inner().expect("it was there a moment ago"))
    }

    pub(crate) fn wait(&self) -> &T {
        self.0.wait()
    }
}

/// The threads work's done on. They're a pool of their own: what's made there is shared out among them, where on the
/// game's own pool a frame's work would wait behind it.
fn pool() -> &'static rayon::ThreadPool {
    static POOL: OnceLock<rayon::ThreadPool> = OnceLock::new();
    POOL.get_or_init(|| {
        let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
        rayon::ThreadPoolBuilder::new().num_threads((cores / 4).max(2)).start_handler(|_| give_way()).build().expect("threads for the workshop")
    })
}

/// Sets up the threads a frame's work is shared out on, this one among them: it does its share instead of sleeping until the
/// others have done it all, which cost every loop a wait to be woken. Three for every five the PC can run at once, since a loop
/// is as slow as its slowest thread and there's always something else wanting a core or two: with a thread for each, on a
/// desktop with a game running, twice as many frames went over 16.7 ms (240 to 380 of 1862 against 113 to 183).
pub(crate) fn share_frames() {
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    go_first();
    let threads = rayon::ThreadPoolBuilder::new().use_current_thread().num_threads((cores * 3 / 5).max(2)).start_handler(|_| go_first());
    // a game that's set them up itself has them its own way
    let _ = threads.build_global();
}

/// Threads for what's wanted in a frame or three and takes longer than one: opening somebody up. The game's own would finish all
/// of it before they got back to a frame.
pub(crate) fn beside() -> &'static rayon::ThreadPool {
    static BESIDE: OnceLock<rayon::ThreadPool> = OnceLock::new();
    BESIDE.get_or_init(|| {
        let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
        rayon::ThreadPoolBuilder::new().num_threads((cores / 2).max(1)).build().expect("threads to work beside the game's")
    })
}

/// Makes something on those threads.
pub(crate) fn soon<T: Send + Sync + 'static>(make: impl FnOnce() -> T + Send + 'static) -> Later<T> {
    static BENCH: Bench = Bench::new();
    BENCH.put(true, beside, make)
}

/// Works cloth out on those threads, which has a bench of its own: it's wanted by the next frame, and somebody being opened can
/// take ten.
pub(crate) fn by_next_frame<T: Send + Sync + 'static>(make: impl FnOnce() -> T + Send + 'static) -> Later<T> {
    static BENCH: Bench = Bench::new();
    BENCH.put(true, beside, make)
}

/// Jobs waiting to be done on a pool's threads, and a few hands that see to them one at a time each.
///
/// They aren't given to the pool itself: a thread that waits there for the rest of its own work takes up whatever else is
/// waiting, a whole other job on top of the one it's in the middle of. With a few hundred people to be made that went a hundred
/// deep, till a thread ran out of stack and the game stopped, with gigabytes of people half made.
struct Bench {
    jobs: Mutex<VecDeque<Job>>,
    some: Condvar,
    begun: Once,
}

/// How many jobs are in hand at once at a bench. Each is shared out on every thread of its pool.
const HANDS: usize = 3;

impl Bench {
    const fn new() -> Bench {
        Bench { jobs: Mutex::new(VecDeque::new()), some: Condvar::new(), begun: Once::new() }
    }

    /// Has something made, before what's waiting already if it's `wanted` now and after it if not.
    fn put<T: Send + Sync + 'static>(&'static self, wanted: bool, pool: fn() -> &'static rayon::ThreadPool, make: impl FnOnce() -> T + Send + 'static) -> Later<T> {
        self.begun.call_once(|| {
            for _ in 0..HANDS {
                std::thread::spawn(move || loop {
                    let mut jobs = self.jobs.lock().unwrap();
                    let job = loop {
                        match jobs.pop_front() {
                            Some(job) => break job,
                            None => jobs = self.some.wait(jobs).unwrap(),
                        }
                    };
                    drop(jobs);
                    // whoever wants what it was making would wait for it for ever
                    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pool().install(job))).is_err() {
                        std::process::abort();
                    }
                });
            }
        });
        let made = Arc::new(OnceLock::new());
        let place = made.clone();
        let job: Job = Box::new(move || {
            let _ = place.set(make());
        });
        let mut jobs = self.jobs.lock().unwrap();
        if wanted {
            jobs.push_front(job);
        } else {
            jobs.push_back(job);
        }
        drop(jobs);
        self.some.notify_one();
        Later(made)
    }
}

/// Has the thread it's called on run only when the game's own threads leave it a core. Every loop a frame shares out waits for
/// the last of its threads, so one that's lost its core to something nobody's in a hurry for holds the whole frame up.
pub(crate) fn give_way() {
    set_priority(-1);
}

/// Has the thread it's called on run before other programs' that want the same core, as whatever's being played should: with
/// something else busy on the PC, a frame's shared loops waited most of their time for a thread that had lost its core.
pub(crate) fn go_first() {
    set_priority(1);
}

#[cfg(windows)]
fn set_priority(above_normal: i32) {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThread() -> isize;
        fn SetThreadPriority(thread: isize, priority: i32) -> i32;
    }
    // it goes on as it was if it can't be changed
    unsafe { SetThreadPriority(GetCurrentThread(), above_normal) };
}

#[cfg(not(windows))]
fn set_priority(_above_normal: i32) {}

/// Makes something in the workshop, after what's waiting there already, or before it if it's `wanted` now.
pub(crate) fn later<T: Send + Sync + 'static>(wanted: bool, make: impl FnOnce() -> T + Send + 'static) -> Later<T> {
    static BENCH: Bench = Bench::new();
    BENCH.put(wanted, pool, make)
}

/// Makes something there's only one of, that others may be waiting for, on threads that do nothing else. A thread that waits
/// for the rest of its work on a shared pool takes up whatever else is queued there meanwhile, and if that wants the very thing
/// it's in the middle of making, it waits for itself for ever: the game froze at the first shot at somebody.
pub(crate) fn apart<T: Send>(make: impl FnOnce() -> T + Send) -> T {
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    let threads = rayon::ThreadPoolBuilder::new().num_threads((cores / 2).max(2)).build().expect("threads to make something with");
    std::thread::scope(|scope| scope.spawn(|| threads.install(make)).join()).unwrap_or_else(|fault| std::panic::resume_unwind(fault))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rayon::prelude::*;
    use std::time::Duration;

    /// Hundreds put up at once, each sharing work out, used to end up a hundred deep on one thread's stack.
    #[test]
    fn a_crowd_of_jobs_is_seen_to_a_few_at_a_time() {
        use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
        static GOING: AtomicUsize = AtomicUsize::new(0);
        static MOST: AtomicUsize = AtomicUsize::new(0);
        let made: Vec<Later<u64>> = (0..300)
            .map(|k| {
                soon(move || {
                    MOST.fetch_max(GOING.fetch_add(1, SeqCst) + 1, SeqCst);
                    let sum = (0..2000u64).into_par_iter().map(|n| (0..200).fold(n + k, |a, b| a.wrapping_mul(31) ^ b)).reduce(|| 0, u64::wrapping_add);
                    GOING.fetch_sub(1, SeqCst);
                    sum
                })
            })
            .collect();
        for made in &made {
            made.wait();
        }
        assert!(MOST.load(SeqCst) <= HANDS, "{} were in hand at once", MOST.load(SeqCst));
    }

    #[test]
    fn jobs_that_all_want_the_same_thing_made_dont_wait_on_each_other() {
        static MADE: OnceLock<u64> = OnceLock::new();
        let (done, finished) = std::sync::mpsc::channel();
        let count = 24;
        for _ in 0..count {
            let done = done.clone();
            let _ = later(false, move || {
                let sum = *MADE.get_or_init(|| apart(|| (0..4000u64).into_par_iter().map(|k| (0..2000).fold(k, |a, b| a.wrapping_mul(31) ^ b)).reduce(|| 0, u64::wrapping_add)));
                let _ = done.send(sum);
            });
        }
        for k in 0..count {
            finished.recv_timeout(Duration::from_secs(20)).unwrap_or_else(|_| panic!("only {k} of {count} ever finished"));
        }
    }
}
