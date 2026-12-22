//! Embedded loopback HTTP server for the GPUI viewer (`dui open`).
//!
//! `server` accepts connections, reads one `http` request each and hands it to the API it names. The
//! APIs share `state`. `run_list` finds saved runs, `opened_archive` turns one into the files the
//! viewer asks for, and `sessions` keeps one `hot_reload` watcher per run, which owns `execution`.
//! `assets` holds the viewer's own files and `snapshots` the rules for serving saved HTML.

mod assets;
mod execution;
mod hot_reload;
mod http;
mod json_file;
mod opened_archive;
mod responsive;
mod run_list;
mod server;
mod sessions;
mod snapshots;
mod state;
#[cfg(test)]
mod test_support;

pub use assets::Preference;
pub use server::serve;
