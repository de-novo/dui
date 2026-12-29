//! Browserless JavaScript execution probe behind the existing `Renderer` port.
//!
//! The adapter executes the already-built client module graph in a short-lived Node
//! process. It never starts a browser, app server, emulator, or dev server. The worker
//! bundle is self-contained apart from Node itself and is written only to a temporary
//! execution directory.

use dui_ports::{
    BrowserlessExecutionJob, BrowserlessExecutionOutput, BrowserlessServerRenderJob,
    BrowserlessServerRenderOutput, FollowEnd, Renderer,
};
use serde_json::Value;
use std::{
    error::Error,
    path::PathBuf,
    sync::{Arc, Weak, atomic::AtomicBool, mpsc},
};

pub mod budget;
mod client;
mod follow;
#[cfg(unix)]
mod owner;
#[cfg(unix)]
pub use owner::init_worker_owner;
mod process;
mod running;
mod server;
mod snapshot;
mod stuck;

// The same standalone sources are compiled to Wasm for the worker.
#[cfg(test)]
#[path = "../../../adapters/browserless-execute/input-rules/lib.rs"]
mod input_rules;
#[cfg(test)]
#[path = "../../../adapters/browserless-execute/key-rules/lib.rs"]
mod key_rules;
#[cfg(test)]
#[path = "../../../adapters/browserless-execute/seeded_words.rs"]
mod seeded_words;
#[cfg(test)]
#[path = "../../../adapters/browserless-execute/server-rules/lib.rs"]
mod server_rules;
#[cfg(test)]
#[path = "../../../adapters/browserless-execute/rules/lib.rs"]
mod worker_rules;

pub use running::end_workers;

/// The initial bounded execution runs before the persistent worker can hear saves.
/// Its observer receives the same input snapshot and completion flag as a long update.
pub type OpeningWatch = Weak<mpsc::Sender<(Value, Arc<AtomicBool>)>>;

#[derive(Default)]
pub struct BrowserlessRenderer {
    node: Option<PathBuf>,
    opening: Option<OpeningWatch>,
}

impl BrowserlessRenderer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_node(node: PathBuf) -> Self {
        Self {
            node: Some(node),
            ..Self::default()
        }
    }

    pub fn watch_opening(&mut self, watch: OpeningWatch) {
        self.opening = Some(watch);
    }

    /// Run a single diagnostic document with explicit deterministic inputs.
    /// Normal rendering and follow sessions use the worker defaults.
    pub fn execute_with_inputs(
        &self,
        job: &BrowserlessExecutionJob,
        fixed_now: Option<i64>,
        seed: Option<u32>,
    ) -> Result<BrowserlessExecutionOutput, Box<dyn Error>> {
        client::execute(
            &self.node(),
            job,
            None,
            self.opening.as_ref(),
            Some(client::DiagnosticInputs { fixed_now, seed }),
        )
    }

    fn node(&self) -> PathBuf {
        self.node.clone().unwrap_or_else(|| PathBuf::from("node"))
    }
}

impl Renderer for BrowserlessRenderer {
    fn capture(
        &mut self,
        _spec: &Value,
        _input: &Value,
        _width: u32,
        _image: &std::path::Path,
    ) -> Result<Value, Box<dyn Error>> {
        Err(process::execution_error(
            "browserless execution is a DOM probe, not a pixel capture renderer",
        ))
    }

    fn execute_browserless(
        &mut self,
        job: &BrowserlessExecutionJob,
    ) -> Result<BrowserlessExecutionOutput, Box<dyn Error>> {
        self.execute_browserless_with_resize(job, None)
    }

    fn execute_browserless_with_resize(
        &mut self,
        job: &BrowserlessExecutionJob,
        measure: Option<&mut dui_ports::ResizeMeasurement<'_>>,
    ) -> Result<BrowserlessExecutionOutput, Box<dyn Error>> {
        trace("OPENS a page once");
        client::execute(&self.node(), job, measure, self.opening.as_ref(), None)
    }

    fn follow_browserless(
        &mut self,
        job: &BrowserlessExecutionJob,
        layout: Option<&mut dyn dui_ports::OpenLayout>,
        take: &mut dyn FnMut(dui_ports::FollowStep) -> bool,
    ) -> Result<FollowEnd, Box<dyn Error>> {
        follow::follow(&self.node(), job, layout, take)
    }

    fn render_browserless_server(
        &mut self,
        job: &BrowserlessServerRenderJob,
    ) -> Result<BrowserlessServerRenderOutput, Box<dyn Error>> {
        server::render(&self.node(), job)
    }
}

#[cfg(test)]
mod tests;

/// Only for measuring.
pub fn trace(text: &str) {
    use std::io::Write as _;
    let Some(file) = std::env::var_os("DUI_TRACE_FILE") else {
        return;
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(file)
    {
        let line = format!("{:.3} dui {text}\n", now.as_secs_f64());
        let _ = file.write_all(line.as_bytes());
    }
}
