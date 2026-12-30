//! Drives Chromium over the DevTools protocol to capture screens.
//!
//! Only explicit capture and login commands start it.

mod api_evidence;
mod api_rules;
mod auth_session;
mod cdp;
mod connection;
mod fidelity;
mod full_page;
mod html_snapshot;
mod install;
mod keyboard;
mod live_proxy;
mod login;
mod network;
mod observation;
#[cfg(test)]
mod open_trace;
mod overlay_reads;
mod overlays;
mod page_reads;
mod render_back;
mod render_tree;
#[cfg(test)]
mod replay_reference;

// Keep the external-project prerequisite separate from the bundled references.
#[test]
#[ignore = "explicit comparison with two prepared Web builds"]
fn replay_project_reference() -> Result<()> {
    replay_reference::projects::record()
}

#[cfg(test)]
#[test]
#[ignore = "explicit GPUI comparison on isolated project archives"]
fn replay_project_viewers() -> Result<()> {
    replay_reference::projects::viewer::record()
}

#[cfg(test)]
#[test]
#[ignore = "explicit save-to-paint comparison in the WebAssembly viewer"]
fn replay_project_saves() -> Result<()> {
    replay_reference::projects::viewer::saves::record()
}

mod request_policy;
mod responses;
mod reveal;
mod screen_reads;
mod settling;
mod startup;
mod traffic;
mod transitions;
mod visit;

pub use connection::Browser;
pub(crate) use fidelity::snapshot_render_back;
pub use install::{executable, missing_detail, version_tag};
pub use login::capture_login_session;
pub(crate) use render_back::render_back_in;
pub(crate) use render_tree::render_tree;
pub(crate) use startup::{BROWSER_LAUNCHES, browser_startup_report};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
