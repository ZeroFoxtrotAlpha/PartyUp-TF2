//! PartyUp's lines in Northstar's log. Northstar also shows each line in the game's console, and only the game's main
//! thread may touch that window. From another thread it can end the game, above all while the game closes and the
//! window is gone already. So a line from another thread waits here, and the main thread writes it with its next frame.

use ::log::Level;
use parking_lot::Mutex;
use std::fmt::Arguments;
use std::sync::OnceLock;
use std::thread::{current, ThreadId};
use std::time::Instant;

/// The game's main thread. Nobody else waits in line until it's known.
static MAIN: OnceLock<ThreadId> = OnceLock::new();
static WAITING: Mutex<Vec<(Level, String, Instant)>> = Mutex::new(Vec::new());
/// A long loading screen has no frames. More than this never comes together there, unless something goes round in circles.
const MOST: usize = 2000;

/// Called once, by the main thread.
pub fn begin() {
    let _ = MAIN.set(current().id());
}

pub fn say(level: Level, line: Arguments) {
    if MAIN.get().is_none_or(|main| *main == current().id()) {
        pass_on();
        return ::log::log!(level, "{line}");
    }
    let mut waiting = WAITING.lock();
    if waiting.len() < MOST {
        waiting.push((level, line.to_string(), Instant::now()));
    }
}

/// Writes what the other threads had to say. The main thread does it with every frame.
pub fn pass_on() {
    let lines = std::mem::take(&mut *WAITING.lock());
    for (level, line, when) in lines {
        match when.elapsed().as_secs() {
            0 | 1 => ::log::log!(level, "{line}"),
            late => ::log::log!(level, "{line} ({late} seconds ago)"),
        }
    }
}

macro_rules! info_ { ($($what:tt)+) => { $crate::log::say(::log::Level::Info, format_args!($($what)+)) } }
macro_rules! warn_ { ($($what:tt)+) => { $crate::log::say(::log::Level::Warn, format_args!($($what)+)) } }
macro_rules! error_ { ($($what:tt)+) => { $crate::log::say(::log::Level::Error, format_args!($($what)+)) } }
pub(crate) use {error_ as error, info_ as info, warn_ as warn};

#[cfg(test)]
mod tests {
    use super::*;

    static GOT: Mutex<Vec<(ThreadId, String)>> = Mutex::new(Vec::new());
    struct Northstar;
    impl ::log::Log for Northstar {
        fn enabled(&self, _: &::log::Metadata) -> bool {
            true
        }
        fn log(&self, record: &::log::Record) {
            let line = record.args().to_string();
            // Other tests have something to say, too.
            if line.starts_with("[test]") {
                GOT.lock().push((current().id(), line));
            }
        }
        fn flush(&self) {}
    }

    #[test]
    fn only_the_main_thread_writes() {
        ::log::set_logger(&Northstar).unwrap();
        ::log::set_max_level(::log::LevelFilter::Info);
        begin();
        let lines = || GOT.lock().iter().map(|(_, l)| l.clone()).collect::<Vec<_>>();
        info!("[test] one");
        std::thread::spawn(|| {
            begin(); // the first one counts
            warn!("[test] two {}", 2);
            error!("[test] three");
        })
        .join()
        .unwrap();
        assert_eq!(lines(), ["[test] one"], "the others wait");
        // In the order they came, also when the main thread has something to say before its next frame.
        info!("[test] four");
        assert_eq!(lines(), ["[test] one", "[test] two 2", "[test] three", "[test] four"]);
        std::thread::spawn(|| (0..MOST + 50).for_each(|i| info!("[test] again {i}"))).join().unwrap();
        assert_eq!(lines().len(), 4);
        pass_on();
        assert!(lines().len() > 4 && lines().len() <= 4 + MOST);
        assert!(GOT.lock().iter().all(|(who, _)| *who == current().id()));
        // The game closes: no frame comes, so nothing is written any more.
        let before = lines().len();
        std::thread::spawn(|| info!("[test] too late")).join().unwrap();
        assert_eq!(lines().len(), before);
    }
}
