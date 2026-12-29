//! Owns the running browser and answering what it asks while a command waits.

use super::{
    Result,
    cdp::{CdpWriter, cdp_read_timeout, read_cdp_message},
    network::PageNetwork,
};
use dui_core::auth::AuthSessionBundle;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap, io::BufReader, os::unix::net::UnixStream, process::Child, sync::Arc,
};

pub struct Browser {
    pub(super) child: Child,
    /// The Chrome process and its profile, killed and removed if dui is interrupted.
    pub(super) _interrupt: [crate::interrupt::Guard; 2],
    pub(super) cdp: Arc<CdpWriter>,
    pub(super) reader: BufReader<UnixStream>,
    /// Bytes of a partial CDP frame already consumed from `reader`. They survive a read
    /// timeout, so retrying a start-up probe cannot corrupt the frame stream.
    pub(super) incoming: Vec<u8>,
    pub(super) network: PageNetwork,
    /// The tab that renders HTML snapshots back for their fidelity, reused across captures.
    pub(super) render_back_session: Option<String>,
    /// Shared header triggers already probed in this run, by width, label and rectangle:
    /// the overlay they opened, or `None` when they opened nothing worth capturing.
    pub(super) overlay_probes: BTreeMap<String, Option<Value>>,
    pub(super) auth_flow_cache: Option<AuthSessionBundle>,
    #[cfg(test)]
    pub(super) open_trace: Option<(String, super::open_trace::OpenTrace)>,
}

impl Drop for Browser {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Browser {
    pub(crate) fn call(
        &mut self,
        session: Option<&str>,
        method: &str,
        params: Value,
    ) -> Result<Value> {
        let wanted = self.cdp.send(session, method, params)?;
        let timeout = cdp_read_timeout(self.reader.get_ref());
        loop {
            self.network.drain_proxy();
            let mut message =
                read_cdp_message(method, timeout, &mut self.reader, &mut self.incoming)?;
            #[cfg(test)]
            if let Some((target, trace)) = &mut self.open_trace
                && message["sessionId"].as_str() == Some(target.as_str())
            {
                trace.observe(&message);
            }
            self.network.handle(&message)?;
            if message["id"].as_u64() == Some(wanted) {
                if let Some(error) = message.get("error") {
                    return Err(format!("{method}: {error}").into());
                }
                return Ok(message["result"].take());
            }
        }
    }

    /// Runs a script in the page for its effect.
    pub(super) fn run_script(&mut self, session: &str, expression: &str) -> Result<()> {
        self.call(
            Some(session),
            "Runtime.evaluate",
            json!({"expression": expression}),
        )?;
        Ok(())
    }

    /// The value of an expression in the page, `null` when it has none.
    pub(super) fn evaluate(&mut self, session: &str, expression: &str) -> Result<Value> {
        self.call(
            Some(session),
            "Runtime.evaluate",
            json!({"expression": expression, "returnByValue": true}),
        )
        .map(script_value)
    }

    /// Like `evaluate`, for an expression that may give a promise.
    pub(super) fn evaluate_async(&mut self, session: &str, expression: &str) -> Result<Value> {
        self.call(
            Some(session),
            "Runtime.evaluate",
            json!({"expression": expression, "awaitPromise": true, "returnByValue": true}),
        )
        .map(script_value)
    }

    pub fn version(&mut self) -> Result<Value> {
        self.call(None, "Browser.getVersion", json!({}))
    }
}

fn script_value(mut reply: Value) -> Value {
    reply
        .pointer_mut("/result/value")
        .map(Value::take)
        .unwrap_or_default()
}
