//! Owns what the page requested and received during a visit.

use super::connection::Browser;

impl Browser {
    /// Record live proxy requests that finished since the last check.
    pub(super) fn drain_proxy(&mut self) {
        while let Ok(done) = self.proxy_done.1.try_recv() {
            if done.visit != self.visit || !done.record_evidence {
                continue;
            }
            self.proxy_pending.remove(&done.url);
            match done.outcome {
                Ok(status) => {
                    self.responses.insert(done.url.clone(), status);
                    if done.record_api_error {
                        self.note_api_status(&done.url, status);
                    }
                }
                Err(reason) => {
                    self.proxy_failures.insert(done.url, reason);
                }
            }
        }
    }

    pub(super) fn note_api_status(&mut self, url: &str, status: u16) {
        if matches!(status, 401 | 403) || status >= 500 {
            self.api_errors.insert(url.to_owned(), status);
        }
    }
}
