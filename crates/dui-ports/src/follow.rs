//! A receipt for the server messages one open document has taken in.
//! The receipt lives only as long as the worker. It never enters a model or a saved run.

use std::{
    collections::BTreeSet,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

/// How long results are refused for newer updates before one is shown as an old one. A page that
/// takes longer to draw than the next save takes to come would show nothing until the saves stop.
pub const FOLLOW_PATIENCE: Duration = Duration::from_secs(3);

/// How long an open document says nothing until that is told once, as [`crate::FollowStep::Quiet`].
pub const FOLLOW_QUIET: Duration = Duration::from_secs(2);

#[derive(Debug, Default)]
struct Arrivals {
    count: u64,
    /// When the first result was refused since one was shown.
    refused: Option<Instant>,
    /// When the server said something last.
    said: Option<Instant>,
}

/// Lays out a document that stays open, for what its own scripts measure.
pub trait OpenLayout: Send {
    /// The page takes in another message of the server. Its layouts are limited anew.
    fn begin(&mut self);
    /// The boxes of `snapshot`, the document at the moment of the read. Nothing leaves the read
    /// without an answer.
    fn measure(&mut self, snapshot: &serde_json::Value) -> Option<serde_json::Value>;
    /// What the layouts since `begin` came to. Nothing when the page asked for none.
    fn report(&self) -> Option<serde_json::Value>;
    /// Where the caller puts the boxes of observed elements that have another size by now.
    fn outdated(&self) -> OutdatedSizes;
}

/// The boxes of a page whose observers were told other sizes. The page hears of them after the
/// step in which they were found, and then comes to one more result.
#[derive(Clone, Debug, Default)]
pub struct OutdatedSizes(Arc<Mutex<Option<serde_json::Value>>>);

impl OutdatedSizes {
    pub fn tell(&self, boxes: serde_json::Value) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(boxes);
    }

    #[must_use]
    pub fn take(&self) -> Option<serde_json::Value> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

/// One writer records each update as it reaches the worker, before the document runs it.
#[derive(Debug, Default)]
pub struct FollowQueue {
    arrivals: Arc<Mutex<Arrivals>>,
    said: Mutex<Said>,
}

/// How many bytes of facts are kept of one open document. A server that says more is taken to say
/// all of it for the first time once more, which only costs another look.
const MOST_SAID: usize = 4 << 20;

#[derive(Debug, Default)]
struct Said {
    /// The single facts of what the server said so far.
    facts: BTreeSet<String>,
    /// How many bytes they have.
    size: usize,
    /// What came since the last batch.
    arrived: Option<Words>,
}

/// Whether the server said something for the first time. The later one counts for several batches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Words {
    /// The page only learned that it cannot connect. No server said anything.
    Nothing,
    /// Only facts that this document had heard before, in any selection and order. A server says
    /// such things of each question, also of one that follows from what it said.
    Repeated,
    New,
}

impl FollowQueue {
    /// A queued update supersedes any result that did not yet take it in.
    pub fn queued(&self) {
        lock(&self.arrivals).count += 1;
    }

    /// The server said `word`, which is an update when some of it is new. What is said again
    /// supersedes no result: a server that never stops would keep each one from being shown.
    pub fn said(&self, word: &str) {
        lock(&self.arrivals).said = Some(Instant::now());
        let mut said = lock(&self.said);
        let mut is_new = false;
        for fact in facts(word) {
            if said.facts.contains(&fact) {
                continue;
            }
            is_new = true;
            said.size += fact.len();
            if said.size > MOST_SAID {
                said.facts.clear();
                said.size = fact.len();
            }
            said.facts.insert(fact);
        }
        if is_new {
            said.arrived = Some(Words::New);
            self.queued();
        }
        said.arrived.get_or_insert(Words::Repeated);
    }

    /// What came since this was asked for the last time. A connection that opens counts as new, and
    /// one that `is_refused` as nothing.
    pub fn arrived(&self, is_refused: bool) -> Words {
        let wordless = match is_refused {
            true => Words::Nothing,
            false => Words::New,
        };
        lock(&self.said).arrived.take().unwrap_or(wordless)
    }

    /// The document starts processing everything received up to this point.
    pub fn batch(&self) -> FollowRevision {
        FollowRevision {
            queue: Arc::clone(&self.arrivals),
            through: lock(&self.arrivals).count,
        }
    }
}

/// Which updates were included in a result. A later unchanged result can confirm it.
#[derive(Clone, Debug)]
pub struct FollowRevision {
    queue: Arc<Mutex<Arrivals>>,
    through: u64,
}

impl FollowRevision {
    /// A worker that opened another document cannot confirm this one's results.
    pub fn covers(&self, previous: &Self) -> bool {
        Arc::ptr_eq(&self.queue, &previous.queue) && self.through >= previous.through
    }

    /// When the server said something last, also what the page has not taken in yet. Whoever holds the
    /// page up while waiting for a word of the server finds it here.
    pub fn last_word(&self) -> Option<Instant> {
        lock(&self.queue).said
    }

    /// Skip work already known to be obsolete. A true result does not authorize
    /// publication because a new message can arrive during preparation.
    pub fn is_current(&self) -> bool {
        lock(&self.queue).count == self.through
    }

    /// Check and publish as one operation with respect to arriving updates. The caller
    /// finishes layout, serialization, I/O and acquisition of the viewer lock first.
    pub fn publish<T>(&self, value: T, publish: impl FnOnce(T)) -> Result<(), T> {
        let mut arrivals = lock(&self.queue);
        if arrivals.count != self.through {
            return Err(value);
        }
        arrivals.refused = None;
        publish(value);
        Ok(())
    }

    /// The result came too late to be the latest one. Since when results are refused by now:
    /// another refusal does not start that time again.
    pub fn refused_since(&self, now: Instant) -> Instant {
        *lock(&self.queue).refused.get_or_insert(now)
    }

    /// The result was shown as an old one.
    pub fn shown_late(&self) {
        lock(&self.queue).refused = None;
    }

    /// The last update that the result shows, counted since its document opened, and how many came
    /// after it.
    pub fn updates(&self) -> [u64; 2] {
        [self.through, lock(&self.queue).count - self.through]
    }
}

/// The single values of a JSON message, each with the names that lead to it. Another message is one
/// fact. A server that lists what it works on sends another selection each time: as whole messages
/// these would stay new for as long as it is asked, but there are only as many facts as things.
fn facts(word: &str) -> Vec<String> {
    let mut facts = Vec::new();
    match serde_json::from_str(word) {
        Ok(message) => collect(&message, String::new(), &mut facts),
        Err(_) => facts.push(word.to_owned()),
    }
    facts
}

fn collect(value: &serde_json::Value, path: String, facts: &mut Vec<String>) {
    match value {
        serde_json::Value::Object(members) if !members.is_empty() => {
            for (name, member) in members {
                collect(member, format!("{path}/{name:?}"), facts);
            }
        }
        serde_json::Value::Array(items) if !items.is_empty() => {
            for item in items {
                collect(item, format!("{path}/"), facts);
            }
        }
        single @ (serde_json::Value::Object(_)
        | serde_json::Value::Array(_)
        | serde_json::Value::String(_)
        | serde_json::Value::Number(_)
        | serde_json::Value::Bool(_)
        | serde_json::Value::Null) => facts.push(format!("{path}={single}")),
    }
}

fn lock<T>(queue: &Mutex<T>) -> MutexGuard<'_, T> {
    queue.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_revision_is_local_to_its_worker_and_covers_only_consumed_messages() {
        let queue = FollowQueue::default();
        let opening = queue.batch();
        queue.queued();
        let first = queue.batch();
        assert_eq!(opening.publish(1, |_| panic!("old opening")), Err(1));
        assert!(first.covers(&opening));
        assert!(!opening.covers(&first));
        assert_eq!(first.publish(7, |n| assert_eq!(n, 7)), Ok(()));
        queue.queued();
        assert_eq!(first.publish(9, |_| panic!("old revision")), Err(9));
        assert!(queue.batch().covers(&first));
        assert!(!FollowQueue::default().batch().covers(&opening));
    }

    #[test]
    fn what_the_server_said_is_kept_up_to_a_limit() {
        let queue = FollowQueue::default();
        let hear = |word: &str| {
            queue.said(word);
            queue.arrived(false)
        };
        assert_eq!(hear("built"), Words::New);
        for save in 0..100 {
            assert_eq!(hear(&format!("{save}{}", "x".repeat(1 << 16))), Words::New);
            assert!(lock(&queue.said).size <= MOST_SAID);
        }
        assert_eq!(hear("built"), Words::New, "it was left out");
        assert_eq!(hear("built"), Words::Repeated);
    }

    #[test]
    fn a_batch_says_nothing_new_when_all_of_it_was_said_before() {
        let queue = FollowQueue::default();
        assert_eq!(queue.arrived(false), Words::New, "a connection opens");
        assert_eq!(queue.arrived(true), Words::Nothing, "none could open");
        for (words, arrived) in [
            (&["built"][..], Words::New),
            (&["built", "built"], Words::Repeated),
            (&["built", "routes", "built"], Words::New),
            (&["routes"], Words::Repeated),
            (&[], Words::New),
            (&[r#"{"open":{"/a":true}}"#], Words::New),
            (&[r#"{"open":{"/b":true}}"#], Words::New),
            (&[r#"{"open":{"/b":true,"/a":true}}"#], Words::Repeated),
            (&[r#"{"open":{"/a":false}}"#], Words::New),
            (&[r#"{"open":{}}"#], Words::New),
            (&[r#"{"files":["/a","/b"]}"#], Words::New),
            (&[r#"{"files":["/b"]}"#], Words::Repeated),
            (&[r#"{"files":["/b"],"time":2}"#], Words::New),
        ] {
            for word in words {
                queue.said(word);
            }
            assert_eq!(queue.arrived(false), arrived, "{words:?}");
        }
        queue.said("built");
        assert_eq!(queue.arrived(true), Words::Repeated, "both at once");
    }

    #[test]
    fn refusals_count_from_the_first_one_until_a_result_is_shown() {
        let start = Instant::now();
        let after = |seconds| start + Duration::from_secs(seconds);
        let queue = FollowQueue::default();
        let first = queue.batch();
        queue.queued();
        assert_eq!(first.updates(), [0, 1]);
        assert_eq!(first.refused_since(start), start);
        let second = queue.batch();
        queue.queued();
        assert_eq!(second.refused_since(after(2)), start);
        second.shown_late();
        assert_eq!(second.refused_since(after(4)), after(4));
        let last = queue.batch();
        assert_eq!(last.publish((), |()| {}), Ok(()));
        assert_eq!(last.updates(), [2, 0]);
        queue.queued();
        assert_eq!(last.refused_since(after(9)), after(9));
    }
}
