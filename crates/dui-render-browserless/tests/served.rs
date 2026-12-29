//! Real loopback replies and the same bounded worker as the CLI.
use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::{Value, json};
use std::{fs, path::Path};
#[path = "served/modules.rs"]
mod modules;
#[path = "served/places.rs"]
mod places;

type File<'a> = (&'a str, &'a str, &'a str);
fn open(page: &str, files: &[File<'_>], project: Option<&Path>) -> (Value, Vec<String>) {
    execute(&Server::new(page, files), project)
}
fn execute(server: &Server, project: Option<&Path>) -> (Value, Vec<String>) {
    let address = server.address;
    let root = tempfile::tempdir().expect("served scratch");
    let html = root.path().join("index.html");
    fs::write(&html, "").expect("input");
    let job = BrowserlessExecutionJob {
        served: true,
        served_address: Some(address.ip()),
        base_url: format!("http://{address}/"),
        artifact_root: root.path().into(),
        html,
        project_root: project.map(Path::to_owned),
        state: json!({}),
        ..BrowserlessExecutionJob::default()
    };
    let result = BrowserlessRenderer::new()
        .execute_browserless(&job)
        .expect("served worker");
    (result.output, server.asked())
}
#[path = "served/server.rs"]
mod server;
use server::Server;
#[path = "served/errors.rs"]
mod errors;
#[path = "served/live.rs"]
mod live;
#[path = "served/page.rs"]
mod page;

#[path = "served/updates.rs"]
mod updates;
