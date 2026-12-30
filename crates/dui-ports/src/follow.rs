//! A receipt for the server messages one open document has taken in.
//! The receipt lives only as long as the worker. It never enters a model or a saved run.

use std::{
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
}

/// One writer records each update as it reaches the worker, before the document runs it.
#[derive(Debug, Default)]
pub struct FollowQueue(Arc<Mutex<Arrivals>>);

impl FollowQueue {
    /// A queued update supersedes any result that did not yet take it in.
    pub fn queued(&self) {
        lock(&self.0).count += 1;
    }

    /// The document starts processing everything received up to this point.
    pub fn batch(&self) -> FollowRevision {
        FollowRevision {
            queue: Arc::clone(&self.0),
            through: lock(&self.0).count,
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

fn lock(queue: &Mutex<Arrivals>) -> MutexGuard<'_, Arrivals> {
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
