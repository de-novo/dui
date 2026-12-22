//! Owns the `auth login` command: signing in by hand and saving the session.

use super::options::{Arguments, Failure};
use crate::{
    chromium,
    ports::{Reply, failure},
};
use serde_json::{Value, json};
use std::{ffi::OsString, fs, path::Path, time::Duration};

struct LoginArguments<'a> {
    url: &'a str,
    out: &'a Path,
    wait_url: Option<&'a str>,
    timeout: Duration,
    headless: bool,
}

fn usage() -> Failure {
    failure(
        2,
        "expected auth login URL [--out FILE] [--wait-url PATTERN] [--timeout SECS] [--headless]",
    )
}

impl<'a> LoginArguments<'a> {
    fn parse(tail: &'a [OsString]) -> Result<Self, Failure> {
        let mut url = None;
        let mut out = Path::new(".dui-auth-state.json");
        let mut wait_url = None;
        let mut timeout_secs: u64 = 300;
        let mut headless = false;
        let mut arguments = Arguments::new(tail);
        while let Some(argument) = arguments.next() {
            match argument.to_str() {
                Some(option @ "--out") => out = arguments.path(option)?,
                Some(option @ "--wait-url") => wait_url = Some(arguments.text(option)?),
                Some(option @ "--timeout") => {
                    timeout_secs = arguments
                        .text(option)?
                        .parse()
                        .map_err(|_| failure(2, "invalid --timeout seconds"))?;
                }
                Some("--headless") => headless = true,
                _ if url.is_some() => {
                    return Err(failure(2, "unexpected argument for auth login"));
                }
                Some(raw) => url = Some(raw),
                None => return Err(failure(2, "invalid UTF-8 login URL")),
            }
        }
        Ok(Self {
            url: url.ok_or_else(usage)?,
            out,
            wait_url,
            timeout: Duration::from_secs(timeout_secs.max(1)),
            headless,
        })
    }
}

pub(super) fn auth_command(tail: &[OsString]) -> Reply {
    let (command, rest) = tail.split_first().ok_or_else(usage)?;
    if command != "login" {
        return Err(failure(2, "expected auth login URL ..."));
    }
    let login = LoginArguments::parse(rest)?;
    let url = dui_core::auth::validate_login_url(login.url).map_err(|e| failure(2, e))?;
    let captured = chromium::capture_login_session(
        &chromium::executable(),
        &url,
        login.wait_url,
        login.timeout,
        login.headless,
    )
    .map_err(|e| failure(3, &e.to_string()))?;
    save_session(login.out, &captured.storage_state).map_err(|e| failure(3, &e.to_string()))?;
    let output = login
        .out
        .canonicalize()
        .unwrap_or_else(|_| login.out.to_path_buf());
    Ok(json!({
        "status": "ok",
        "output": output,
        "url": captured.url,
        "origin": captured.origin,
        "cookies": captured.cookies_count,
        "localStorage": captured.local_storage_count,
        "sessionStorage": captured.session_storage_count,
    }))
}

/// Saves the session so that only its owner can read it.
fn save_session(path: &Path, storage_state: &Value) -> std::io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, serde_json::to_vec_pretty(storage_state)?)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}
