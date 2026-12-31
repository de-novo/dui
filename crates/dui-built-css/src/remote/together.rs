//! Fetches several resources at the same time and hands them over in the order they were asked for.

use super::{AskAs, RemoteResource, RequestMode, offline, resolve};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{Condvar, Mutex, MutexGuard, PoisonError},
    thread,
};

/// How many requests run at once to one host, as browsers do over HTTP/1.1.
pub const MAX_AT_ONCE_PER_HOST: usize = 6;
/// How many requests run at once over all hosts. Two hosts that do not answer leave room.
pub const MAX_AT_ONCE: usize = 16;
/// How many bytes may wait for an earlier answer before no further request starts.
const MAX_WAITING_BYTES: u64 = 32 * 1024 * 1024;

/// One resource that is wanted.
#[derive(Clone, Copy, Debug)]
pub struct Wanted<'a> {
    pub url: &'a str,
    pub max_bytes: u64,
    pub mode: RequestMode,
    pub name: AskAs,
}

/// Fetches every resource of `wanted` and gives each result to `take` in that order, whichever
/// answer comes first. No further request starts once `take` answers false.
pub fn fetch_all(
    wanted: &[Wanted<'_>],
    take: &mut dyn FnMut(usize, Result<RemoteResource, String>) -> bool,
) {
    let hosts = wanted.iter().map(|one| host_of(one.url)).collect();
    let work = |index: usize| {
        let one = &wanted[index];
        resolve(one.url, one.max_bytes, one.mode, one.name, offline())
    };
    let size = |result: &Result<RemoteResource, String>| {
        result
            .as_ref()
            .map_or(0, |resource| resource.bytes.len() as u64)
    };
    in_order(hosts, &work, &size, take);
}

fn host_of(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_default()
}

struct State<T> {
    waiting: VecDeque<usize>,
    /// How many run now, by host.
    running: BTreeMap<String, usize>,
    done: Vec<Option<T>>,
    /// The bytes in `done`.
    held: u64,
    /// The one that is handed over next.
    next: usize,
    stopped: bool,
}

struct Shared<T> {
    hosts: Vec<String>,
    state: Mutex<State<T>>,
    changed: Condvar,
}

impl<T> Shared<T> {
    fn lock(&self) -> MutexGuard<'_, State<T>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait<'s>(&self, state: MutexGuard<'s, State<T>>) -> MutexGuard<'s, State<T>> {
        self.changed
            .wait(state)
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The next one that may start, once there is one.
    fn start(&self) -> Option<usize> {
        let mut state = self.lock();
        loop {
            if state.stopped || state.waiting.is_empty() {
                return None;
            }
            let may_start = |index: &usize| {
                let running = state.running.get(&self.hosts[*index]);
                running.is_none_or(|count| *count < MAX_AT_ONCE_PER_HOST)
                    && (state.held < MAX_WAITING_BYTES || *index == state.next)
            };
            if let Some(position) = state.waiting.iter().position(may_start) {
                let index = state.waiting.remove(position)?;
                *state.running.entry(self.hosts[index].clone()).or_default() += 1;
                return Some(index);
            }
            state = self.wait(state);
        }
    }

    fn end(&self, index: usize, result: T, bytes: u64) {
        let mut state = self.lock();
        if let Some(count) = state.running.get_mut(&self.hosts[index]) {
            *count -= 1;
        }
        state.held += bytes;
        state.done[index] = Some(result);
        self.changed.notify_all();
    }

    fn stop(&self) {
        self.lock().stopped = true;
        self.changed.notify_all();
    }
}

/// Lets nobody wait for a result that a thread which panicked will not give.
struct StopsOnPanic<'a, T>(&'a Shared<T>);

impl<T> Drop for StopsOnPanic<'_, T> {
    fn drop(&mut self) {
        if thread::panicking() {
            self.0.stop();
        }
    }
}

fn in_order<T: Send>(
    hosts: Vec<String>,
    work: &(dyn Fn(usize) -> T + Sync),
    size: &(dyn Fn(&T) -> u64 + Sync),
    take: &mut dyn FnMut(usize, T) -> bool,
) {
    let count = hosts.len();
    let shared = Shared {
        hosts,
        state: Mutex::new(State {
            waiting: (0..count).collect(),
            running: BTreeMap::new(),
            done: (0..count).map(|_| None).collect(),
            held: 0,
            next: 0,
            stopped: false,
        }),
        changed: Condvar::new(),
    };
    thread::scope(|scope| {
        for _ in 0..count.min(MAX_AT_ONCE) {
            scope.spawn(|| {
                let _stops = StopsOnPanic(&shared);
                while let Some(index) = shared.start() {
                    let result = work(index);
                    let bytes = size(&result);
                    shared.end(index, result, bytes);
                }
            });
        }
        let _stops = StopsOnPanic(&shared);
        for index in 0..count {
            let mut state = shared.lock();
            while state.done[index].is_none() && !state.stopped {
                state = shared.wait(state);
            }
            let Some(result) = state.done[index].take() else {
                return;
            };
            state.held -= size(&result);
            state.next = index + 1;
            shared.changed.notify_all();
            drop(state);
            if !take(index, result) {
                shared.stop();
                return;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::atomic::{AtomicUsize, Ordering},
        time::Duration,
    };

    fn hosts(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    fn collected(hosts: Vec<String>, work: &(dyn Fn(usize) -> usize + Sync)) -> Vec<usize> {
        let mut taken = Vec::new();
        in_order(hosts, work, &|_| 1, &mut |index, result| {
            assert_eq!(index, result);
            taken.push(result);
            true
        });
        taken
    }

    #[test]
    fn answers_in_reverse_order_are_handed_over_in_the_order_of_the_questions() {
        // Each one ends only after the one behind it has ended.
        let ended = AtomicUsize::new(6);
        let taken = collected(hosts(&["a"; 6]), &|index| {
            while ended.load(Ordering::SeqCst) != index + 1 {
                thread::yield_now();
            }
            ended.store(index, Ordering::SeqCst);
            index
        });
        assert_eq!(taken, [0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn a_host_and_all_hosts_together_have_a_limit() {
        let most = |names: Vec<String>| {
            let (now, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
            let count = names.len();
            let taken = collected(names, &|index| {
                most.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                thread::sleep(Duration::from_millis(5));
                now.fetch_sub(1, Ordering::SeqCst);
                index
            });
            assert_eq!(taken.len(), count);
            most.into_inner()
        };
        assert!(most(hosts(&["a"; 20])) <= MAX_AT_ONCE_PER_HOST);
        let many = (0..40).map(|index| format!("host-{index}")).collect();
        assert!(most(many) <= MAX_AT_ONCE);
    }

    #[test]
    fn a_host_that_does_not_answer_holds_no_other_host() {
        // The first eight wait until everything of the other host is there.
        let mut names = hosts(&["dead"; 8]);
        names.extend(hosts(&["alive"; 12]));
        let alive = AtomicUsize::new(0);
        let taken = collected(names, &|index| {
            if index < 8 {
                while alive.load(Ordering::SeqCst) < 12 {
                    thread::yield_now();
                }
            } else {
                alive.fetch_add(1, Ordering::SeqCst);
            }
            index
        });
        assert_eq!(taken, (0..20).collect::<Vec<_>>());
    }

    #[test]
    fn answers_that_wait_for_an_earlier_one_have_a_limit_and_an_end_is_an_end() {
        let started = AtomicUsize::new(0);
        let mut taken = 0;
        // The first one ends last. The others are as large as may wait altogether.
        in_order(
            (0..30).map(|index| format!("host-{index}")).collect(),
            &|index| {
                started.fetch_add(1, Ordering::SeqCst);
                if index == 0 {
                    thread::sleep(Duration::from_millis(50));
                }
                index
            },
            &|_| MAX_WAITING_BYTES,
            &mut |_, _| {
                taken += 1;
                false
            },
        );
        assert_eq!(taken, 1);
        assert!(started.into_inner() <= MAX_AT_ONCE);
        collected(Vec::new(), &|index| index);
    }
}
