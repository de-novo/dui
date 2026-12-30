//! When dui itself asks the server for many files. Some servers tell all open pages of each question,
//! also the pages of dui.

use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

/// How long after a question the server can still speak of it.
pub(super) const TRAIL: Duration = Duration::from_secs(1);

pub(super) fn diag(text: &str) {
    use std::io::Write;
    if let Ok(path) = std::env::var("XDIAG") {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(format!("{path}.{}", std::process::id()))
        {
            let _ = file.write_all(format!("{} {text}\n", now.as_millis()).as_bytes());
        }
    }
}

#[derive(Default)]
pub(super) struct Asking(Mutex<Questions>);

#[derive(Default)]
struct Questions {
    /// How many looks, loads and other questions ask now.
    running: usize,
    /// When the last one ended.
    ended: Option<Instant>,
}

/// Lasts as long as the questions of one look or load, or as one question.
pub(super) struct Running<'a>(&'a Asking);

impl Asking {
    fn lock(&self) -> MutexGuard<'_, Questions> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn begin(&self) -> Running<'_> {
        self.lock().running += 1;
        diag("asks");
        Running(self)
    }

    /// Asks one `question`.
    pub(super) fn during<T>(&self, question: impl FnOnce() -> T) -> T {
        let _running = self.begin();
        question()
    }

    /// Whether what the server says at `now` can be about a question of dui.
    pub(super) fn is_recent(&self, now: Instant) -> bool {
        let questions = self.lock();
        let is_near = |ended: Instant| now.duration_since(ended) < TRAIL;
        questions.running > 0 || questions.ended.is_some_and(is_near)
    }
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        let mut questions = self.0.lock();
        questions.running -= 1;
        questions.ended = Some(Instant::now());
        diag("asked");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_server_can_speak_of_a_question_until_a_while_after_it() {
        let asking = Asking::default();
        assert!(!asking.is_recent(Instant::now()));
        let look = asking.begin();
        let load = asking.begin();
        drop(look);
        let later = Instant::now() + TRAIL * 100;
        assert!(asking.is_recent(later), "one asks still");
        drop(load);
        assert!(asking.is_recent(Instant::now()));
        assert!(!asking.is_recent(later));
    }
}
