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
    /// The renderer of this process. With the `v8` feature, `DUI_JS_ENGINE=v8` runs the client
    /// worker in V8 embedded in `dui` (step A of the V8 plan, beside Node): `DUI_V8_PROGRAM` names
    /// that `dui` binary, else this executable is it. Otherwise Node runs the worker.
    pub fn new() -> Self {
        #[cfg(feature = "v8")]
        if std::env::var_os("DUI_JS_ENGINE").is_some_and(|engine| engine == "v8") {
            let program = std::env::var_os("DUI_V8_PROGRAM")
                .map(PathBuf::from)
                .or_else(|| std::env::current_exe().ok());
            if let Some(program) = program {
                return Self::with_v8(program);
            }
        }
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

    /// Runs `run` with the program of the client worker: Node, or `dui` with its V8 engine.
    fn with_program<R>(&self, run: impl FnOnce(client::Program<'_>) -> R) -> R {
        #[cfg(feature = "v8")]
        if let Some(dui) = &self.v8 {
            return run(client::Program::V8(dui));
        }
        run(client::Program::Node(&self.node()))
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
        self.with_program(|program| client::execute(program, job, measure))
    }

    fn follow_browserless(
        &mut self,
        job: &BrowserlessExecutionJob,
        take: &mut dyn FnMut(dui_ports::FollowStep) -> bool,
    ) -> Result<FollowEnd, Box<dyn Error>> {
        self.with_program(|program| follow::follow(program, job, take))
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
