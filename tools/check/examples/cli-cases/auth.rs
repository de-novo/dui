//! Capture screens behind a login from saved storage, a login request and a browser login, then
//! write the change between two captures as Markdown.
use super::{Case, Env, Result, Value, find, fs, hosts, json, path, read, string};

const HEADLINE: &str = "headline.txt";
const PASSWORD: &str = "s3cr3t-pass";
const SESSION: &str = "app_session=login-cookie-ok; Path=/; HttpOnly";

/// The application's own server. Its headline is a source file that the check edits.
pub(super) fn page_for_headline(request: &hosts::Request) -> hosts::Page {
    match fs::read_to_string(HEADLINE) {
        Ok(headline) => page(request, &headline),
        Err(error) => hosts::Page::html(500, error.to_string()),
    }
}

/// Cookie sessions protect the server pages, a stored token the editor, and one login request
/// issues both.
fn page(request: &hosts::Request, headline: &str) -> hosts::Page {
    use hosts::Page;
    let cookie = request.header("cookie");
    let authorized = ["storage-cookie-ok", "login-cookie-ok"]
        .iter()
        .any(|value| cookie.contains(&format!("app_session={value}")));
    match request.path.as_str() {
        "/api/login" if request.method == "POST" => {
            let body: Value = serde_json::from_slice(&request.body).unwrap_or_default();
            if body["email"] == "demo@example.com" && body["password"] == PASSWORD {
                Page::json(200, &json!({"data":{"token":"jwt-from-login-ok"}}))
                    .with("set-cookie", SESSION)
            } else {
                Page::json(401, &json!({"error":"unauthorized"}))
            }
        }
        "/auto-login" => Page::html(200, include_str!("auth/auto-login.html").trim_end())
            .with("set-cookie", SESSION),
        "/dashboard" | "/projects" if !authorized => {
            Page::html(401, "<html><body><h1>Sign In Required</h1></body></html>")
        }
        "/projects" => Page::html(
            200,
            "<html><body><h1>Authenticated Projects</h1><a href='/dashboard'>Dashboard</a></body></html>",
        ),
        "/dashboard" => Page::html(
            200,
            format!(
                "<html><body><h1>{headline}</h1><a href='/projects'>Projects</a></body></html>"
            ),
        ),
        "/editor" => Page::html(200, include_str!("auth/editor.html").trim_end()),
        _ => Page::html(200, "<html><body><h1>Public Home</h1></body></html>"),
    }
}

/// Capture the dashboard and these other routes. Returns the report.
fn capture(
    c: &Case,
    env: Env,
    name: &str,
    routes: &[&str],
    auth: (&str, Value),
    extra: &[&str],
) -> Result<Value> {
    let mut manifest = json!({
        "host": "command",
        "command": hosts::command(&["auth"])?,
        "path": "/dashboard",
        "widths": [1280],
        "scenarios": routes.iter().map(|route| json!({"path":route})).collect::<Vec<_>>(),
    });
    manifest[auth.0] = auth.1;
    // Captures of the same configuration share one manifest file.
    let file = c.site.join(format!("dui-{}.json", auth.0));
    fs::write(&file, manifest.to_string())?;
    let out = c.dir.path().join(name);
    let mut args = vec!["run", path(&c.site), path(&file), path(&out)];
    args.extend(extra);
    c.expect(env, &args, 0)?;
    let report = read(out.join("report.json"))?;
    assert_eq!(
        report["coverage"]["verified"],
        routes.len() + 1,
        "{name}: {}",
        report["cells"]
    );
    Ok(report)
}
fn shows(report: &Value, route: &str, text: &str) {
    let cell = find(&report["cells"], "path", route);
    let seen = string(&cell["observation"]["text"]);
    assert!(seen.contains(text), "{route}: {seen}");
}

pub(super) fn check(c: &Case) -> Result<Value> {
    let headline = c.site.join(HEADLINE);
    fs::write(&headline, "Workspace Dashboard v1")?;
    fs::write(
        c.site.join("storage-state.json"),
        json!({
            "cookies": [{"name":"app_session","value":"storage-cookie-ok","domain":"127.0.0.1"}],
            "origins": [{
                "origin": "http://127.0.0.1",
                "localStorage": [{"name":"jwtToken","value":"storage-jwt-ok"}],
            }],
        })
        .to_string(),
    )?;
    let stored = |name: &str, extra: &[&str]| {
        let state = ("storageState", json!("storage-state.json"));
        capture(c, &[], name, &["/projects", "/editor"], state, extra)
    };
    let first = stored("out-storage-1", &[])?;
    shows(&first, "/dashboard", "Workspace Dashboard v1");
    shows(&first, "/editor", "Authenticated Editor");

    let flow = login_request(c)?;

    fs::write(&headline, "Workspace Dashboard v2")?;
    stored("out-storage-2", &["--force"])?;
    let [before, after] = ["out-storage-1", "out-storage-2"].map(|name| c.dir.path().join(name));
    let args = ["diff", path(&before), path(&after), "--markdown"];
    let markdown = c.expect(&[], &args, 0)?.stdout;
    for text in [
        "## dui UI Diff Summary",
        "| `/dashboard` | `1280px` | `changed` |",
        "Workspace Dashboard v1",
        "Workspace Dashboard v2",
    ] {
        assert!(markdown.contains(text), "missing {text}:\n{markdown}");
    }

    let login = browser_login(c)?;
    Ok(json!({
        "status": "ok",
        "storageStateVerified": first["coverage"]["verified"],
        "authFlowVerified": flow["coverage"]["verified"],
        "authLoginVerified": login["coverage"]["verified"],
        "secretRedacted": true,
        "markdownDiffLines": markdown.trim().split('\n').count(),
    }))
}

/// The password comes from the environment and never reaches the archive.
fn login_request(c: &Case) -> Result<Value> {
    let flow = json!({
        "type": "request",
        "method": "POST",
        "path": "/api/login",
        "body": {"email":"demo@example.com","password":"env:DEMO_AUTH_PASSWORD"},
        "tokenJsonPath": "data.token",
        "localStorageKey": "jwtToken",
    });
    let report = capture(
        c,
        &[("DEMO_AUTH_PASSWORD", PASSWORD)],
        "out-flow",
        &["/editor"],
        ("authFlow", flow),
        &[],
    )?;
    shows(&report, "/editor", "Authenticated Editor");
    let saved = fs::read_to_string(c.dir.path().join("out-flow/manifest.json"))?;
    ensure!(
        !saved.contains(PASSWORD),
        "the password is in manifest.json"
    );
    assert!(saved.contains("<redacted>"), "{saved}");
    Ok(report)
}

/// Sign in through a browser page and capture with the session that it leaves.
fn browser_login(c: &Case) -> Result<Value> {
    let origin = hosts::origin(|request| page(request, "Captured Login Dashboard"))?;
    let state = c.site.join("captured-state.json");
    let args = [
        "auth",
        "login",
        &format!("{origin}/auto-login"),
        "--out",
        path(&state),
        "--wait-url",
        "/dashboard",
        "--timeout",
        "20",
        "--headless",
    ];
    let reply = c.expect(&[], &args, 0)?;
    for secret in ["login-cookie-ok", "captured-jwt-ok"] {
        ensure!(
            !reply.stdout.contains(secret),
            "dui printed a session value"
        );
    }
    let summary = reply.json()?;
    assert_eq!(summary["status"], "ok");
    assert!(summary["cookies"].as_u64() >= Some(1), "{summary}");
    assert_eq!(summary["localStorage"], 1);
    assert_eq!(summary["sessionStorage"], 1);
    let state = ("storageState", json!("captured-state.json"));
    capture(c, &[], "out-captured-auth", &["/editor"], state, &[])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_session_opens_the_dashboard() {
        let request = |path: &str, cookie: &str| hosts::Request {
            path: path.into(),
            headers: [("cookie".to_owned(), cookie.to_owned())].into(),
            ..Default::default()
        };
        let status = |path: &str, cookie: &str| page(&request(path, cookie), "Home").status;
        assert_eq!(status("/dashboard", ""), 401);
        assert_eq!(status("/projects", "app_session=other"), 401);
        assert_eq!(status("/dashboard", "app_session=login-cookie-ok"), 200);
        let login = |password: &str| {
            let request = hosts::Request {
                method: "POST".into(),
                path: "/api/login".into(),
                body: json!({"email":"demo@example.com","password":password})
                    .to_string()
                    .into_bytes(),
                ..Default::default()
            };
            page(&request, "Home").status
        };
        assert_eq!([login(PASSWORD), login("")], [200, 401]);
    }
}
