//! Work in turns. A layout can take longer than a frame of a viewer, so it is written as a
//! future that rests between its steps ([`turn`]). Whoever polls it decides how long it goes on
//! ([`go_on`]) and can drop it at any rest. Nothing here waits for anything: a future that has
//! not ended can always go on, and the result does not depend on the rests.

use std::{
    future::Future,
    pin::{Pin, pin},
    task::{Context, Poll, Waker},
};

thread_local! { pub static AT: std::cell::Cell<Option<&'static std::panic::Location<'static>>> = const { std::cell::Cell::new(None) }; }
#[track_caller]
pub fn turn() -> Turn {
    AT.set(Some(std::panic::Location::caller()));
    Turn { rested: false }
}

pub struct Turn {
    rested: bool,
}

impl Future for Turn {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> {
        if self.rested {
            return Poll::Ready(());
        }
        self.rested = true;
        Poll::Pending
    }
}

/// Goes on with `work` until it ends or, after a step, it is `late`. Always takes a step.
pub fn go_on<F: Future + ?Sized>(
    mut work: Pin<&mut F>,
    mut late: impl FnMut() -> bool,
) -> Option<F::Output> {
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(done) = work.as_mut().poll(&mut context) {
            return Some(done);
        }
        if late() {
            return None;
        }
    }
}

/// Does the whole `work` at once.
pub fn finish<F: Future>(work: F) -> F::Output {
    let mut work = pin!(work);
    loop {
        if let Some(done) = go_on(work.as_mut(), || false) {
            return done;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn count(to: usize) -> usize {
        let mut sum = 0;
        for number in 0..to {
            turn().await;
            sum += number;
        }
        sum
    }

    #[test]
    fn work_goes_on_where_it_rested() {
        let mut work = pin!(count(4));
        let mut calls = 0;
        let done = loop {
            calls += 1;
            if let Some(done) = go_on(work.as_mut(), || true) {
                break done;
            }
        };
        assert_eq!((done, calls), (finish(count(4)), 5));
    }
}
