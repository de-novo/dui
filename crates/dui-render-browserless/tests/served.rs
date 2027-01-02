//! Real loopback replies and the same bounded worker as the CLI.
use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::{Value, json};
use std::{fs, net::SocketAddr, path::Path};
#[path = "served/modules.rs"]
mod modules;
#[path = "served/places.rs"]
mod places;

type File<'a> = (&'a str, &'a str, &'a str);
fn open(page: &str, files: &[File<'_>], project: Option<&Path>) -> (Value, Vec<String>) {
    execute(&Server::new(page, files), project)
}
fn execute(server: &Server, project: Option<&Path>) -> (Value, Vec<String>) {
    let output = attempt(server, project).expect("served worker");
    (output, server.asked())
}
fn attempt(server: &Server, project: Option<&Path>) -> Result<Value, String> {
    let address = server.address;
    let root = tempfile::tempdir().expect("served scratch");
    let html = root.path().join("index.html");
    fs::write(&html, "").expect("input");
    let job = job(address, root.path(), project);
    let result = BrowserlessRenderer::new().execute_browserless(&job);
    result
        .map(|result| result.output)
        .map_err(|error| error.to_string())
}
/// The page of the server at `address`, with `root` for what it answers.
fn job(address: SocketAddr, root: &Path, project: Option<&Path>) -> BrowserlessExecutionJob {
    BrowserlessExecutionJob {
        served: true,
        served_address: Some(address.ip()),
        base_url: format!("http://{address}/"),
        artifact_root: root.into(),
        html: root.join("index.html"),
        project_root: project.map(Path::to_owned),
        state: json!({}),
        ..BrowserlessExecutionJob::default()
    }
}
#[path = "served/server.rs"]
mod server;
use server::Server;
#[path = "served/clock.rs"]
mod clock;
#[path = "served/errors.rs"]
mod errors;
#[path = "served/follow.rs"]
mod follow;
#[path = "served/greeting.rs"]
mod greeting;
#[path = "served/interfaces.rs"]
mod interfaces;
#[path = "served/live.rs"]
mod live;
#[path = "served/navigation.rs"]
mod navigation;
#[path = "served/page.rs"]
mod page;
#[path = "served/public_files.rs"]
mod public_files;
#[path = "served/renewal.rs"]
mod renewal;
#[path = "served/update_client.rs"]
mod update_client;

#[path = "served/updates.rs"]
mod updates;
