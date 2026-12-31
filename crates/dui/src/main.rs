mod analysis;
mod android;
mod archive;
mod archive_text;
mod astro_map;
mod audit;
mod browserless_execution;
mod browserless_expand;
mod cache;
mod capture_manifest;
mod chromium;
mod cli;
mod comments;
mod coverage;
mod declared_shell;
mod design_audit;
mod diff;
mod document_ancestry;
mod electron;
mod executed_routes;
mod expand_font_assets;
mod expand_image_assets;
mod expanded_archive;
mod expanded_json;
mod gpui;
mod graphql_shape;
mod host;
mod html_map;
mod interrupt;
mod ios;
mod layout_boxes;
mod live;
mod map_links;
mod mcp;
mod message_source;
mod motion_frame;
mod native_capture;
mod native_map;
mod nextjs;
mod os_language;
mod os_scrollbar;
mod recheck;
mod reference;
mod remote_resources;
mod replay;
mod restyle;
mod retry;
mod route_inventory;
mod screen_map;
mod script_effects;
mod served_changes;
mod served_documents;
mod served_fonts;
mod served_inputs;
mod served_page;
mod served_texts;
mod served_words;
mod server_contracts;
mod session_state;
mod silent_save;
mod snapshot_assets;
mod source_assertions;
#[cfg(feature = "source-edit")]
mod source_edit;
mod source_inputs;
mod stacks;
mod surface;
mod temporary;
mod transition;
mod tsx_map;
mod tui;
mod typescript;
mod universal_web;
mod update;
mod viewer;
mod vite_package;
mod vite_routes;
mod vite_typescript;
mod vue;

pub(crate) use dui_app::{compiler_oracle, graph_view, inspect};
pub(crate) use dui_loopback as loopback;
pub(crate) use dui_ports::{self as ports, Reply, failure};
pub(crate) use dui_storage as sqlite_store;

use serde_json::Value;
use std::{env, process::ExitCode};

fn main() -> ExitCode {
    #[cfg(unix)]
    dui_render_browserless::init_worker_owner();
    if env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == executed_routes::SCAN_INPUTS)
    {
        return match executed_routes::scan_inputs() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        };
    }
    if let Some(code) = graphql_shape::child() {
        return code;
    }
    let _temporary = temporary::hold_folders();
    let (code, body) = match cli::run_with(env::args_os().skip(1).collect()) {
        Ok(body) => (0, body),
        Err(err) => err,
    };
    interrupt::wait_if_interrupted();
    if let Some(raw) = body.get("__rawStdout").and_then(Value::as_str) {
        print!("{raw}");
    } else if !body.is_null() {
        println!("{body}");
    }
    ExitCode::from(code)
}
