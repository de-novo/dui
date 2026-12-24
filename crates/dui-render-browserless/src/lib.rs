//! Browserless JavaScript execution probe behind the existing `Renderer` port.
//!
//! The adapter executes the already-built client module graph in a short-lived Node
//! process. It never starts a browser, app server, emulator, or dev server. The worker
//! bundle is self-contained apart from Node itself and is written only to a temporary
//! execution directory.

use dui_ports::{
    BrowserlessExecutionJob, BrowserlessExecutionOutput, BrowserlessServerRenderJob,
    BrowserlessServerRenderOutput, Renderer,
};
use serde_json::Value;
use std::{error::Error, path::PathBuf};

pub mod budget;
mod client;
mod process;
mod server;
mod snapshot;
#[cfg(feature = "v8")]
pub mod v8_engine;

#[derive(Default)]
pub struct BrowserlessRenderer {
    node: Option<PathBuf>,
    /// `dui` itself, when the worker runs in its embedded V8 instead of Node.
    #[cfg(feature = "v8")]
    v8: Option<PathBuf>,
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

    /// Runs the client worker in V8 embedded in `dui`: `program` is the `dui` binary, started with
    /// [`v8_engine::CHILD_COMMAND`]. Server renders stay with Node.
    #[cfg(feature = "v8")]
    pub fn with_v8(program: PathBuf) -> Self {
        Self {
            v8: Some(program),
            ..Self::default()
        }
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
        #[cfg(feature = "v8")]
        if let Some(dui) = &self.v8 {
            return client::execute(client::Program::V8(dui), job, measure);
        }
        client::execute(client::Program::Node(&self.node()), job, measure)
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
