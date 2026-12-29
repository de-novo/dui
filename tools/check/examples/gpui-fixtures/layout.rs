//! The GPUI evidence binary writes logical bounds, presents a frame, then announces it.
use serde::Deserialize;
use std::{
    fs,
    io::{BufRead, BufReader, Read},
    path::Path,
    process::{ChildStdout, Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

#[derive(Deserialize)]
struct Frame {
    ready: bool,
    renderer: String,
    width: f64,
    height: f64,
}

#[derive(Deserialize)]
struct Bounds {
    id: String,
    width: f64,
    height: f64,
}

fn wait_for_frame(stdout: ChildStdout, timeout: Duration) -> Result<(), String> {
    let (sender, receiver) = mpsc::channel();
    // Keep the deadline independent of partial lines and an unresponsive window.
    thread::Builder::new()
        .spawn(move || {
            for line in BufReader::new(stdout.take(64 * 1024))
                .lines()
                .map_while(Result::ok)
            {
                if let Ok(frame) = serde_json::from_str::<Frame>(&line)
                    && frame.ready
                    && frame.renderer == "gpui"
                    && frame.width == 390.0
                    && frame.height == 844.0
                {
                    let _ = sender.send(());
                    return;
                }
            }
        })
        .map_err(|err| err.to_string())?;
    receiver
        .recv_timeout(timeout)
        .map_err(|error| format!("GPUI did not become ready: {error}"))
}

fn draw(input: &Path, binary: &Path, timeout: Duration) -> Result<Vec<Bounds>, String> {
    // Never let an earlier run, or a simultaneous check of the same model, supply the boxes.
    let scratch = tempfile::tempdir().map_err(|err| err.to_string())?;
    let output = scratch.path().join("bounds.json");
    let mut child = Command::new(binary)
        .arg("--input")
        .arg(input)
        .args(["--width", "390", "--height", "844", "--bounds-out"])
        .arg(&output)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|err| format!("could not start {}: {err}", binary.display()))?;
    let frame = child
        .stdout
        .take()
        .ok_or_else(|| "missing GPUI output".to_owned())
        .and_then(|stdout| wait_for_frame(stdout, timeout));
    // The native app keeps its window open after presenting. Reap it on every outcome.
    let _ = child.kill();
    child.wait().map_err(|err| err.to_string())?;
    frame?;
    let bytes = fs::read(output).map_err(|err| format!("bounds were not exported: {err}"))?;
    serde_json::from_slice(&bytes).map_err(|err| format!("invalid bounds: {err}"))
}

fn target<'a>(boxes: &'a [Bounds], id: &str) -> Result<&'a Bounds, String> {
    let mut found = boxes.iter().filter(|b| b.id == id);
    let Some(rect) = found.next() else {
        return Err(format!("missing {id}"));
    };
    if found.next().is_some() {
        return Err(format!("duplicate {id}"));
    }
    Ok(rect)
}

fn check(name: &str, boxes: &[Bounds]) -> Result<(), String> {
    match name {
        "layout-wrap-390.json" => {
            let rect = target(boxes, "node:wrap-target")?;
            if (rect.width - 390.0).abs() > 1.0 || rect.height <= 22.0 {
                return Err(format!(
                    "expected wrapped text 390±1px wide and taller than 22px, got {}×{}",
                    rect.width, rect.height
                ));
            }
        }
        "layout-max-width.json" => {
            let rect = target(boxes, "node:max-target")?;
            if (rect.width - 240.0).abs() > 1.0 {
                return Err(format!(
                    "expected content-box maxWidth plus padding of 240±1px, got {}",
                    rect.width
                ));
            }
        }
        "fallback-inheritance.json" => {
            target(boxes, "node:inherited-link")?;
            target(boxes, "node:ua-link")?;
        }
        _ => return Err(format!("unknown layout fixture {name}")),
    }
    Ok(())
}

pub(super) fn verify(fixtures: &Path, binary: &Path, timeout: Duration) -> Result<(), String> {
    let mut failures = Vec::new();
    for name in [
        "layout-wrap-390.json",
        "layout-max-width.json",
        "fallback-inheritance.json",
    ] {
        let bounds =
            draw(&fixtures.join(name), binary, timeout).map_err(|err| format!("{name}: {err}"))?;
        if let Err(error) = check(name, &bounds) {
            failures.push(format!("{name}: {error}"));
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}

#[cfg(test)]
mod tests;
