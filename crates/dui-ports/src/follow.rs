//! A receipt for the server messages one open document has taken in.
//! The receipt lives only as long as the worker. It never enters a model or a saved run.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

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
pub struct FollowQueue(Arc<Mutex<u64>>);

impl FollowQueue {
    /// A queued update supersedes any result that did not yet take it in.
    pub fn queued(&self) {
        *lock(&self.0) += 1;
    }

    /// The document starts processing everything received up to this point.
    pub fn batch(&self) -> FollowRevision {
        FollowRevision {
            queue: Arc::clone(&self.0),
            through: *lock(&self.0),
        }
    }
}

/// Which updates were included in a result. A later unchanged result can confirm it.
#[derive(Clone, Debug)]
pub struct FollowRevision {
    queue: Arc<Mutex<u64>>,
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
        *lock(&self.queue) == self.through
    }

    /// Check and publish as one operation with respect to arriving updates. The caller
    /// finishes layout, serialization, I/O and acquisition of the viewer lock first.
    pub fn publish<T>(&self, value: T, publish: impl FnOnce(T)) -> Result<(), T> {
        let queued = lock(&self.queue);
        if *queued != self.through {
            return Err(value);
        }
        publish(value);
        Ok(())
    }
}

fn lock(queue: &Mutex<u64>) -> MutexGuard<'_, u64> {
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
}
