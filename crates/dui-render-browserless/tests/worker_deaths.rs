//! A worker that dies says why, and never with the source text of its bundle.
#![cfg(unix)]

use dui_ports::{BrowserlessExecutionJob, Renderer as _};
use dui_render_browserless::BrowserlessRenderer;
use std::{env, fs, os::unix::fs::PermissionsExt as _};

const SECRET: &str = "a_name_in_the_bundle";

/// The reason that a user sees when `script` runs in the worker after its own code, at the end
/// of a source line of 2 MB.
fn reason(script: &str) -> String {
    let folder = tempfile::tempdir().expect("folder");
    let at = |name: &str| folder.path().join(name);
    let padding = format!("var {SECRET};").repeat(2 * 1024 * 1024 / (SECRET.len() + 5));
    fs::write(at("last.js"), format!("\n{padding}{script}")).expect("script");
    fs::write(at("index.html"), "<!doctype html><p>Page</p>").expect("page");
    let node = env::split_paths(&env::var_os("PATH").expect("search path"))
        .map(|folder| folder.join("node"))
        .find(|file| file.is_file())
        .expect("node");
    let start = format!(
        "#!/bin/sh\nfor word in \"$@\"; do\n  case \"$word\" in */worker.js) /bin/cat '{}' >> \"$word\";; esac\ndone\nexec '{}' \"$@\"\n",
        at("last.js").display(),
        node.display()
    );
    fs::write(at("node"), start).expect("program");
    fs::set_permissions(at("node"), fs::Permissions::from_mode(0o755)).expect("executable");
    let job = BrowserlessExecutionJob {
        artifact_root: folder.path().to_owned(),
        html: at("index.html"),
        state: serde_json::json!({}),
        ..BrowserlessExecutionJob::default()
    };
    let ended = BrowserlessRenderer::with_node(at("node")).execute_browserless(&job);
    ended.expect_err("the worker died").to_string()
}

fn assert_short(reason: &str) {
    assert!(!reason.contains(SECRET), "{reason:.2000}");
    assert!(reason.len() < 5_000, "{}", reason.len());
}

#[test]
fn an_uncaught_error_is_told_with_its_message_and_stack() {
    let said = reason(
        "process.removeAllListeners('uncaughtException'); \
         throw new TypeError('The cart is empty\\nat localhost:8080');",
    );
    assert_short(&said);
    let message = "worker exited with exit status: 1: TypeError: The cart is empty\nat localhost:8080\n    at ";
    assert!(said.contains(message), "{said}");
}

#[test]
fn a_worker_that_cannot_start_names_the_missing_function() {
    let said = reason("import { notThere } from 'node:module';");
    assert_short(&said);
    let message = "does not provide an export named 'notThere'";
    assert!(said.contains(message), "{said}");
}

#[test]
fn a_worker_that_was_killed_names_the_signal() {
    let said = reason("process.kill(process.pid, 'SIGKILL');");
    assert_eq!(
        said,
        "execution-crashed: worker exited with signal: 9 (SIGKILL)"
    );
}
