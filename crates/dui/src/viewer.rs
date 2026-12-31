//! Embedded loopback HTTP server for the GPUI viewer (`dui open`).
//!
//! `server` accepts connections, reads one `http` request each and hands it to the API it names. The
//! APIs share `state`. `run_list` finds saved runs, `opened_archive` turns one into the files the
//! viewer asks for, and `sessions` keeps one `hot_reload` watcher per run, which owns `execution`.
//! `live` follows the shown screen in the developer's own server when `dui open` is given one.
//! `assets` holds the viewer's own files and `snapshots` the rules for serving saved HTML.

mod api;
mod assets;
mod executed_card;
mod execution;
mod hot_reload;
mod http;
mod json_file;
mod live;
mod opened_archive;
mod run_list;
mod screen_models;
mod server;
mod sessions;
mod snapshots;
mod state;
#[cfg(test)]
mod test_support;

pub use assets::Preference;
pub(crate) use run_list::built_run;
pub use run_list::saved_run_dirs;
pub use server::{ViewerOptions, follow_beside, serve};
