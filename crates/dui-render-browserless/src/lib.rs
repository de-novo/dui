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
use std::{error::Error, path::PathBuf};

pub mod budget;
mod client;
mod follow;
mod process;
mod running;
mod server;
mod snapshot;
mod stuck;

// The same standalone sources are compiled to Wasm for the worker.
#[cfg(test)]
#[path = "../../../adapters/browserless-execute/rules/lib.rs"]
mod worker_rules;

pub use running::end_workers;

#[derive(Default)]
pub struct BrowserlessRenderer {
    node: Option<PathBuf>,
}

impl BrowserlessRenderer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_node(node: PathBuf) -> Self {
        Self { node: Some(node) }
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
        client::execute(&self.node(), job, measure)
    }

    fn follow_browserless(
        &mut self,
        job: &BrowserlessExecutionJob,
        take: &mut dyn FnMut(dui_ports::FollowStep) -> bool,
    ) -> Result<FollowEnd, Box<dyn Error>> {
        follow::follow(&self.node(), job, take)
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
