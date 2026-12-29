//! Explain failed screens, end an interrupted run cleanly and paint at the recorded geometry.
use super::{Case, Env, Path, Result, Value, array, find, fs, hosts, json, path, read, string};
use std::time::{Duration, Instant};

pub(super) fn page(request: &hosts::Request) -> hosts::Page {
    use hosts::Page;
    let html = |body: &str| Page::html(200, body.trim_end());
    match request.path.as_str() {
        "/not-found" => Page::html(404, "<html><body><h1>404 Not Found</h1></body></html>"),
        "/server-error" => Page::html(500, "<html><body><h1>500 Error</h1></body></html>"),
        "/api/me" => {
            let signed_in = request.authorization.as_deref() == Some("Bearer ok");
            let (status, body) = if signed_in {
                (200, json!({"name":"Ada"}))
            } else {
                (401, json!({"error":"unauthorized"}))
            };
            Page {
                status,
                kind: "application/json",
                body: body.to_string(),
            }
        }
        "/account" => html(include_str!("reliability/account.html")),
        "/clock" => html(include_str!("reliability/clock.html")),
        "/feed" => html(include_str!("reliability/feed.html")),
        "/moved" => html(include_str!("reliability/moved.html")),
        "/shell" => html(include_str!("reliability/shell.html")),
        _ => html(include_str!("reliability/ok.html")),
    }
}

struct Captured {
    code: Option<i32>,
    report: Value,
}
impl Captured {
    fn cell(&self) -> &Value {
        &self.report["cells"][0]
    }
}

/// Capture the test server with these manifest fields.
fn capture(c: &Case, name: &str, fields: Value) -> Result<Captured> {
    let manifest = manifest(c, name, fields)?;
    let out = c.dir.path().join(format!("out-{name}"));
    let reply = c.execute(&[], &["run", path(&c.site), path(&manifest), path(&out)])?;
    Ok(Captured {
        code: reply.code,
        report: read(out.join("report.json"))?,
    })
}
fn manifest(c: &Case, name: &str, fields: Value) -> Result<std::path::PathBuf> {
    let mut manifest = json!({
        "host": "command",
        "command": hosts::command(&["reliability"])?,
        "widths": [375],
    });
    manifest
        .as_object_mut()
        .ok_or("invalid manifest")?
        .extend(fields.as_object().ok_or("invalid fields")?.clone());
    let file = c.site.join(format!("dui-{name}.json"));
    fs::write(&file, manifest.to_string())?;
    Ok(file)
}
/// A screen that is ready when its heading is.
fn screen(route: &str, extra: Value) -> Result<Value> {
    let mut fields = json!({"path":route,"readySelector":"h1"});
    fields
        .as_object_mut()
        .ok_or("invalid manifest")?
        .extend(extra.as_object().ok_or("invalid fields")?.clone());
    Ok(fields)
}

pub(super) fn check(c: &Case) -> Result<Value> {
    let summary = http_errors(c)?;
    api_errors(c)?;
    changing_pages(c)?;
    interrupt(c)?;

    let valid = capture(
        c,
        "ok",
        json!({"path":"/ok","scenarios":[
            {"path":"/ok","queryParams":{"tab":"a"}},
            {"path":"/ok","queryParams":{"tab":"b"}},
        ]}),
    )?;
    assert_eq!(valid.code, Some(0));
    c.run(&["audit", path(&c.dir.path().join("out-ok"))])?;
    paint(c)?;
    Ok(summary)
}

/// A page that answers 404 or 500 is not verified.
fn http_errors(c: &Case) -> Result<Value> {
    let run = capture(
        c,
        "errors",
        json!({"path":"/ok","scenarios":[{"path":"/not-found"},{"path":"/server-error"}]}),
    )?;
    assert_eq!(run.code, Some(5), "failed pages must not exit 0");
    let cell = |route: &str| find(&run.report["cells"], "path", route);
    assert_eq!(cell("/ok")["status"], "verified");
    for route in ["/not-found", "/server-error"] {
        assert_eq!(cell(route)["status"], "unverified", "{route}");
        assert_eq!(cell(route)["reason"], "http-error", "{route}");
    }
    Ok(json!({
        "status": "ok",
        "notFoundReason": cell("/not-found")["reason"],
        "serverErrorReason": cell("/server-error")["reason"],
    }))
}

/// A screen whose own API call fails is not verified unless the manifest expects it.
fn api_errors(c: &Case) -> Result {
    let account = |name: &str, extra: Value| capture(c, name, screen("/account", extra)?);
    let signed_out = account("signed-out", json!({}))?;
    assert_eq!(signed_out.code, Some(5));
    let cell = signed_out.cell();
    assert_eq!(cell["status"], "unverified");
    assert_eq!(cell["reason"], "api-error: 401 /api/me");
    assert_eq!(cell["observation"]["apiErrors"], json!({"/api/me":401}));
    let signed_in = account("signed-in", json!({"localStorage":{"token":"ok"}}))?;
    assert_eq!(
        signed_in.cell()["status"],
        "verified",
        "{}",
        signed_in.cell()["reason"]
    );
    assert_eq!(signed_in.code, Some(0));
    let expected = account("expected-401", json!({"expectedApiErrors":["/api/*"]}))?;
    assert_eq!(
        expected.cell()["status"],
        "verified",
        "{}",
        expected.cell()["reason"]
    );
    Ok(())
}

fn matches(pattern: &str, reason: &Value) -> Result {
    ensure!(
        regex::Regex::new(pattern)?.is_match(string(reason)),
        "expected {pattern}: {reason}"
    );
    Ok(())
}

/// A clock and a spinner do not hold a screen back. A growing feed ends at the settle budget
/// and names the node that kept changing. An unverified cell names each cause.
fn changing_pages(c: &Case) -> Result {
    let started = Instant::now();
    let clock = capture(
        c,
        "clock",
        screen("/clock", json!({"settleTimeoutMs":8000}))?,
    )?;
    let elapsed = started.elapsed();
    let cell = clock.cell();
    assert_eq!(cell["status"], "verified", "{}", cell["reason"]);
    assert_eq!(cell["observation"]["settled"], true);
    let ignored = super::sorted(
        array(&cell["observation"]["ignoredChanges"])
            .iter()
            .map(|change| string(&change["node"])),
    );
    assert_eq!(ignored, ["#clock", "svg#0"]);
    assert!(elapsed < Duration::from_secs(8), "settled in {elapsed:?}");

    let brief = json!({"settleTimeoutMs":1500});
    let feed = capture(c, "feed", screen("/feed", brief.clone())?)?;
    assert_eq!(feed.code, Some(5));
    let cell = feed.cell();
    assert_eq!(cell["status"], "unverified");
    matches(r"^unsettled: li#\d+ added", &cell["reason"])?;
    assert_eq!(cell["observation"]["settled"], false);

    let moved = capture(c, "moved", screen("/moved", json!({}))?)?;
    assert_eq!(moved.cell()["reason"], "redirected: /moved → /landing");
    let shell = capture(c, "shell", screen("/shell", brief)?)?;
    matches(
        r"^not-ready: h1 \+ unsettled: li#\d+ added",
        &shell.cell()["reason"],
    )
}

/// SIGTERM removes the staging directory and exits with 128 + 15.
#[cfg(unix)]
fn interrupt(c: &Case) -> Result {
    use rustix::process::{Pid, Signal, kill_process};
    use std::{
        process::{Command, Stdio},
        thread::sleep,
    };
    let home = c.dir.path().join("home-interrupt");
    let manifest = manifest(
        c,
        "interrupt",
        json!({"path":"/feed","widths":[375,1280],"readySelector":"h1","settleTimeoutMs":30000}),
    )?;
    let pattern = home.join(".dui/projects/*/runs/.pending-*");
    let pending = || -> Result<usize> {
        let mut count = 0;
        for entry in glob::glob(path(&pattern))? {
            count += usize::from(entry?.is_dir());
        }
        Ok(count)
    };
    let mut running = Command::new(&c.binary)
        .args(["run", path(&c.site), path(&manifest)])
        .arg(c.dir.path().join("out-interrupt"))
        .env("HOME", &home)
        .env("DUI_CONCURRENCY", "2")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    for _ in 0..200 {
        if pending()? > 0 {
            break;
        }
        sleep(Duration::from_millis(100));
    }
    let staged = pending()?;
    sleep(Duration::from_millis(1500));
    kill_process(Pid::from_child(&running), Signal::TERM)?;
    let status = running.wait()?;
    assert_eq!(staged, 1, "the run staged its output");
    assert_eq!(status.code(), Some(143));
    assert_eq!(
        pending()?,
        0,
        "the interrupted run left its staging directory"
    );
    Ok(())
}
#[cfg(not(unix))]
fn interrupt(_c: &Case) -> Result {
    Err("the interrupt check needs Unix signals".into())
}

/// A classic scrollbar can wrap a row that fits when scrollbars are hidden. Compare the full
/// page image with the recorded control centers, one of which is below the viewport.
fn paint(c: &Case) -> Result {
    let site = c.dir.path().join("tall");
    fs::create_dir(&site)?;
    fs::write(
        site.join("index.html"),
        include_str!("reliability/tall.html").trim_end(),
    )?;
    let manifest = site.join("dui.json");
    fs::write(
        &manifest,
        json!({"host":"static","path":"/","widths":[600],"readySelector":"button"}).to_string(),
    )?;
    let out = c.dir.path().join("out-tall");
    let env: Env = &[];
    c.expect(env, &["run", path(&site), path(&manifest), path(&out)], 0)?;
    let report = read(out.join("report.json"))?;
    let cell = &report["cells"][0];
    let buttons: Vec<_> = array(&cell["observation"]["renderTree"])
        .iter()
        .filter(|node| node["tag"] == "button")
        .collect();
    assert_eq!(buttons.len(), 3);
    let image = Image::read(&out.join(string(&cell["image"])))?;
    for button in buttons {
        let at = |start: &str, size: &str| {
            let rect = &button["rect"];
            Some((rect[start].as_f64()? + rect[size].as_f64()? / 2.0).floor() as usize)
        };
        let (Some(x), Some(y)) = (at("x", "width"), at("y", "height")) else {
            return Err(format!("invalid button bounds: {button}").into());
        };
        assert_eq!(
            image.color(x, y)?,
            string(&button["style"]["backgroundColor"]),
            "paint at {x},{y} must match the recorded geometry"
        );
    }
    Ok(())
}

struct Image {
    width: usize,
    channels: usize,
    bytes: Vec<u8>,
}
impl Image {
    fn read(file: &Path) -> Result<Self> {
        let mut decoder = png::Decoder::new(std::io::BufReader::new(fs::File::open(file)?));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info()?;
        let mut bytes = vec![0; reader.output_buffer_size().ok_or("image is too large")?];
        let info = reader.next_frame(&mut bytes)?;
        Ok(Self {
            width: info.width as usize,
            channels: info.color_type.samples(),
            bytes,
        })
    }
    /// The pixel in the form that computed styles use.
    fn color(&self, x: usize, y: usize) -> Result<String> {
        ensure!(x < self.width, "x {x} is outside the image");
        let start = (y * self.width + x) * self.channels;
        let pixel = self
            .bytes
            .get(start..start + self.channels)
            .ok_or_else(|| format!("y {y} is outside the image"))?;
        let [red, green, blue] = match pixel {
            [red, green, blue] | [red, green, blue, _] => [red, green, blue],
            [gray] | [gray, _] => [gray, gray, gray],
            _ => return Err("unexpected PNG channels".into()),
        };
        Ok(format!("rgb({red}, {green}, {blue})"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_account_answers_only_its_own_token() {
        let request = |authorization: Option<&str>| hosts::Request {
            path: "/api/me".into(),
            authorization: authorization.map(str::to_owned),
        };
        assert_eq!(page(&request(Some("Bearer ok"))).status, 200);
        assert_eq!(page(&request(Some("Bearer "))).status, 401);
        assert_eq!(page(&request(None)).status, 401);
    }

    #[test]
    fn colors_come_from_the_requested_pixel() {
        let image = Image {
            width: 2,
            channels: 3,
            bytes: vec![0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
        };
        assert_eq!(image.color(1, 0).expect("pixel"), "rgb(1, 2, 3)");
        assert_eq!(image.color(0, 1).expect("pixel"), "rgb(4, 5, 6)");
        assert!(image.color(2, 0).is_err());
        assert!(image.color(0, 2).is_err());
    }
}
