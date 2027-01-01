//! Owns saving the session of a login done by hand.

use super::{
    Result, api_rules::ApiRules, connection::Browser, request_policy::ApiMode,
    startup::into_browser,
};
use dui_chromium::{BrowserProcess, CDP_TIMEOUT};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    path::Path,
    time::{Duration, Instant},
};

const LOGIN_ARGS: [&str; 10] = [
    "--remote-debugging-pipe",
    "--disable-background-networking",
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-component-update",
    "--disable-sync",
    "--disable-extensions",
    "--disable-dev-shm-usage",
    "--password-store=basic",
    "--use-mock-keychain",
];

/// Reads where the page is and what it stored.
const READ_PAGE_SESSION: &str = r#"(() => {
                const readStore = (st) => {
                    const out = {};
                    try {
                        for (let i = 0; i < st.length; i++) {
                            const k = st.key(i);
                            if (k !== null) out[k] = st.getItem(k) ?? "";
                        }
                    } catch {}
                    return out;
                };
                return {
                    url: window.location.href,
                    origin: window.location.origin,
                    localStorage: readStore(window.localStorage),
                    sessionStorage: readStore(window.sessionStorage),
                };
            })()"#;

pub struct LoginCapture {
    pub url: String,
    pub origin: String,
    pub cookies_count: usize,
    pub local_storage_count: usize,
    pub session_storage_count: usize,
    pub storage_state: Value,
}

pub fn capture_login_session(
    executable: &Path,
    start_url: &str,
    wait_url_substring: Option<&str>,
    timeout: Duration,
    headless: bool,
) -> Result<LoginCapture> {
    if !executable.is_file() {
        return Err("Chromium executable not found; set DUI_CHROMIUM".into());
    }
    let profile = tempfile::tempdir()?;
    let mut args = LOGIN_ARGS.to_vec();
    if headless {
        args.push("--headless");
    }
    // The user's own login may go anywhere and send anything.
    let rules = ApiRules::new(String::new(), ApiMode::Live, true);
    let process = BrowserProcess::spawn(
        executable,
        "dui-chromium-login",
        &args,
        profile.path(),
        Some(CDP_TIMEOUT),
    )?;
    let mut browser = into_browser(process, profile.path(), rules);

    let deadline = Instant::now() + timeout;
    let session = browser.open_login_page(start_url)?;
    match wait_url_substring {
        Some(pattern) => browser.wait_for_url(&session, pattern, deadline)?,
        None => {
            eprintln!(
                "Complete login in the Chromium window opened at {start_url}, then press Enter here to save storageState..."
            );
            let mut line = String::new();
            let _ = std::io::stdin().read_line(&mut line);
        }
    }
    browser.save_login(&session, start_url)
}

impl Browser {
    fn open_login_page(&mut self, start_url: &str) -> Result<String> {
        let target =
            self.call(None, "Target.createTarget", json!({ "url": "about:blank" }))?["targetId"]
                .as_str()
                .ok_or("missing created targetId")?
                .to_owned();
        let session = self.call(
            None,
            "Target.attachToTarget",
            json!({ "targetId": target, "flatten": true }),
        )?["sessionId"]
            .as_str()
            .ok_or("missing browser sessionId")?
            .to_owned();
        for domain in ["Page.enable", "Network.enable", "Runtime.enable"] {
            let _ = self.call(Some(&session), domain, json!({}));
        }
        self.call(Some(&session), "Page.navigate", json!({ "url": start_url }))?;
        Ok(session)
    }

    fn wait_for_url(&mut self, session: &str, pattern: &str, deadline: Instant) -> Result<()> {
        loop {
            let url = self
                .evaluate(session, "window.location.href")
                .ok()
                .and_then(|url| url.as_str().map(str::to_owned))
                .unwrap_or_default();
            if url.contains(pattern) {
                // Allow a brief tick for post-redirect storage writes to settle.
                std::thread::sleep(Duration::from_millis(250));
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(format!(
                    "timed out waiting for URL containing {pattern:?} (last URL: {url:?})"
                )
                .into());
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    fn save_login(&mut self, session: &str, start_url: &str) -> Result<LoginCapture> {
        let page = self.evaluate(session, READ_PAGE_SESSION)?;
        let origin = page["origin"].as_str().unwrap_or("").to_owned();
        let local_storage = string_fields(&page["localStorage"]);
        let session_storage = string_fields(&page["sessionStorage"]);
        let cookies = self
            .call(None, "Storage.getCookies", json!({}))
            .or_else(|_| self.call(Some(session), "Network.getCookies", json!({})))?["cookies"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let storage_state = dui_core::auth::build_storage_state_json(
            &origin,
            &cookies,
            &local_storage,
            &session_storage,
        );
        Ok(LoginCapture {
            url: page["url"].as_str().unwrap_or(start_url).to_owned(),
            origin,
            cookies_count: storage_state["cookies"].as_array().map_or(0, Vec::len),
            local_storage_count: local_storage.len(),
            session_storage_count: session_storage.len(),
            storage_state,
        })
    }
}

fn string_fields(value: &Value) -> BTreeMap<String, String> {
    value
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(key, value)| Some((key.clone(), value.as_str()?.to_owned())))
        .collect()
}
