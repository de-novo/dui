//! One journal per worker. Only integer references and virtual times cross
//! this boundary. Addresses, payloads, callbacks and signals stay with the host.
#[path = "delivery/batch.rs"]
mod batch;
#[path = "../../../crates/dui-core/src/state_machine/recorded/delivery/order.rs"]
mod order;
use order::*;
use std::cell::RefCell;

#[derive(Clone, Copy, Default)]
struct Task {
    source: u32,
    channel: u32,
    token: u32,
    index: u32,
    kind: u32,
    delay: f64,
    due: Option<f64>,
    sequence: u32,
    cancelled: bool,
    time: f64,
}

impl Task {
    fn waiting(self) -> bool {
        self.sequence == 0 && self.due.is_some()
    }
}

#[derive(Default)]
struct Journal {
    tasks: Vec<Task>,
    invalid: bool,
    sequence: u32,
    through: u32,
    view: Vec<usize>,
}

impl Journal {
    fn append(&mut self, task: Task) {
        if self.tasks.len() >= RECORDS || !task.delay.is_finite() || task.delay < 0.0 {
            self.invalid = true;
            return;
        }
        self.tasks.push(task);
    }

    fn declare(&mut self, task: Task) {
        let last = self.tasks.last().filter(|p| p.channel == task.channel);
        if self.tasks.len() >= EVENTS_MAX
            || task.token == 0
            || !(1..=CHANNELS as u32).contains(&task.channel)
            || task.source > SOCKET
            || task.delay > HORIZON as f64
            || !accepts(task.source, last.map_or(0, |p| p.kind), task.kind)
            || task.index != last.map_or(0, |p| p.index + 1)
            || last.is_some_and(|p| {
                p.delay > task.delay || p.source != task.source || p.token != task.token
            })
        {
            self.invalid = true;
            return;
        }
        self.append(task);
    }

    fn claim(&mut self, source: u32, token: u32, now: f64) -> u32 {
        let Some(first) = self
            .tasks
            .iter()
            .find(|p| p.token == token && token != 0 && p.source == source && p.due.is_none())
        else {
            return 0;
        };
        let channel = first.channel;
        for task in &mut self.tasks {
            if task.source == source && task.channel == channel {
                task.due = Some(now + task.delay);
            }
        }
        channel
    }

    fn timer(&mut self, channel: u32, repeat: bool, now: f64, delay: f64) {
        let source = if repeat { INTERVAL } else { TIMEOUT };
        self.append(Task {
            channel,
            source,
            delay,
            due: Some(now + delay),
            kind: TICK,
            ..Task::default()
        });
    }

    fn finish(&mut self, source: u32, channel: u32, index: u32, now: f64, cancel: bool) -> bool {
        let mut any = false;
        let mut next = None;
        for task in &mut self.tasks {
            let matches = if source == 0 {
                task.source == TIMEOUT || task.source == INTERVAL
            } else {
                source == task.source
            };
            if !task.waiting() || !matches || task.channel != channel {
                continue;
            }
            if !cancel && (source != 0 && index != task.index || task.due != Some(now)) {
                self.invalid = true;
                return false;
            }
            any = true;
            self.sequence += 1;
            task.sequence = self.sequence;
            task.cancelled = cancel;
            task.time = now;
            if !cancel {
                if task.source == INTERVAL {
                    next = Some(Task {
                        source: INTERVAL,
                        channel,
                        delay: task.delay,
                        due: Some(now + task.delay),
                        index: task.index + 1,
                        kind: TICK,
                        ..Task::default()
                    });
                }
                break;
            }
        }
        if let Some(next) = next {
            self.append(next);
        }
        any
    }

    fn snapshot(&mut self) -> i32 {
        if self.invalid {
            return -1;
        }
        self.view.clear();
        self.view.extend((0..self.tasks.len()).filter(|&i| {
            let seq = self.tasks[i].sequence;
            seq == 0 || seq > self.through
        }));
        self.view.sort_by_key(|&i| {
            let n = self.tasks[i].sequence;
            (n == 0, n)
        });
        self.view.len() as i32
    }
}

thread_local! {
    static JOURNAL:RefCell<Journal>=RefCell::default();
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_delivery_declare(
    source: u32,
    channel: u32,
    token: u32,
    index: u32,
    kind: u32,
    delay: f64,
) {
    JOURNAL.with_borrow_mut(|j| {
        j.declare(Task {
            source,
            channel,
            token,
            index,
            kind,
            delay,
            ..Task::default()
        })
    });
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_delivery_claim(source: u32, token: u32, now: f64) -> i32 {
    JOURNAL.with_borrow_mut(|j| {
        let channel = j.claim(source, token, now);
        if channel == 0 {
            return 0;
        }
        transfer(&j.indices(source, channel)).map_or(-1, |size| size as i32)
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_delivery_timer(channel: u32, repeat: bool, now: f64, delay: f64) {
    JOURNAL.with_borrow_mut(|j| j.timer(channel, repeat, now, delay))
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_delivery_finish(
    source: u32,
    channel: u32,
    index: u32,
    now: f64,
    cancel: bool,
) -> bool {
    JOURNAL.with_borrow_mut(|j| j.finish(source, channel, index, now, cancel))
}
pub(super) fn invalidate() {
    JOURNAL.with_borrow_mut(|j| j.invalid = true);
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_delivery_snapshot() -> i32 {
    JOURNAL.with_borrow_mut(|j| {
        j.batch()
            .and_then(|report| transfer(&report))
            .map_or(-1, |size| size as i32)
    })
}

/// The fixed labels and numeric fields in queue and delivery reports are ASCII.
pub(super) fn transfer(report: &str) -> Option<usize> {
    use super::utf16;
    if !report.is_ascii() || utf16::dui_utf16(report.len()).is_null() {
        return None;
    }
    utf16::edit(|units| {
        for (word, byte) in units.iter_mut().zip(report.bytes()) {
            *word = u16::from(byte);
        }
    });
    Some(report.len())
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_delivery_advance() {
    JOURNAL.with_borrow_mut(|j| j.through = j.sequence);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_occurrence_is_claimed_once_and_cancellation_does_not_resolve() {
        let mut j = Journal::default();
        for channel in 1..=2 {
            j.declare(Task {
                source: FETCH,
                channel,
                token: 7,
                kind: RESPONSE,
                delay: 8.0,
                ..Task::default()
            });
        }
        assert_eq!(j.claim(SOCKET, 7, 1.0), 0);
        assert_eq!(j.claim(FETCH, 7, 1.0), 1);
        assert!(j.finish(FETCH, 1, 0, 3.0, true));
        assert!(!j.finish(FETCH, 1, 0, 9.0, false));
        assert_eq!(j.claim(FETCH, 7, 3.0), 2);
        assert!(j.finish(FETCH, 2, 0, 11.0, false));
        assert_eq!(j.claim(FETCH, 7, 11.0), 0);
        assert_eq!(j.snapshot(), 2);
        assert!(j.tasks[0].cancelled);
        assert_eq!(j.tasks[1].sequence, 2);
    }

    #[test]
    fn requeue_before_callback_and_keep_unopened_work_across_visits() {
        let mut j = Journal::default();
        j.declare(Task {
            source: SOCKET,
            channel: 1,
            kind: OPEN,
            token: 1,
            delay: 9.0,
            ..Task::default()
        });
        j.timer(1, true, 0.0, 5.0);
        assert!(j.finish(0, 1, 0, 5.0, false));
        assert!(j.finish(0, 1, 0, 5.0, true));
        assert_eq!(j.snapshot(), 3);
        assert_eq!(j.view, [1, 2, 0]);
        assert_eq!(j.tasks[2].due, Some(10.0));
        j.through = j.sequence;
        assert_eq!(j.snapshot(), 1);
        assert_eq!(j.view, [0]);
        for i in 0..RECORDS {
            j.timer(i as u32 + 2, false, 10.0, 0.0);
        }
        assert_eq!(j.snapshot(), -1);
    }
}
