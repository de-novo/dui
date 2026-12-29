use super::*;
use crate::pages::verify_with;
use serde_json::json;
use std::{env, fs, path::Path};

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn reaped_leader_is_no_longer_a_signal_target() -> Result {
    let mut child = Command::new(env::current_exe()?)
        .arg("--list")
        .stdout(Stdio::null())
        .spawn()?;
    assert!(child.wait()?.success());
    assert_eq!(has_exited(&child), Err(rustix::io::Errno::CHILD));
    Ok(())
}

#[test]
fn command_failures_are_bounded_and_do_not_validate_a_page() -> Result {
    let dir = tempfile::tempdir()?;
    let binary = dir
        .path()
        .join(format!("test-dui{}", env::consts::EXE_SUFFIX));
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("examples/viewer-check/pages/driver/tests/stub.rs");
    assert!(
        Command::new("rustc")
            .arg("--edition=2024")
            .arg(source)
            .arg("-o")
            .arg(&binary)
            .status()?
            .success()
    );
    let set_mode = |value| fs::write(binary.with_extension("mode"), value);
    let site = dir.path().join("site");
    fs::create_dir(&site)?;
    assert!(verify_with(&site, 8080, &binary).is_err());
    fs::write(site.join("sample.html"), "test")?;
    for (mode, expected) in [
        ("ok", None),
        (
            "failure",
            Some("map failed for /sample.html: exit 3: capture failed"),
        ),
        ("partial", Some("map exit 5")),
        (
            "audit-failure",
            Some("audit failed for /sample.html: exit 2"),
        ),
    ] {
        set_mode(mode)?;
        let result = verify_with(&site, 8080, &binary);
        if let Some(message) = expected {
            let error = result.expect_err("must fail").to_string();
            assert!(error.contains(message), "{error}");
        } else {
            assert_eq!(result?, json!({"pages":1, "cells":2}));
        }
        for record in ["home", "project"] {
            let path = fs::read_to_string(binary.with_extension(record))?;
            assert!(!Path::new(&path).exists(), "leaked {record}");
            fs::remove_file(binary.with_extension(record))?;
        }
    }
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        set_mode("descendant")?;
        let (code, _) = bounded(&mut Command::new(&binary), Duration::from_secs(5), 1024)?;
        assert_eq!(code, 0);
        let marker = File::open(binary.with_extension("held"))?;
        let start = Instant::now();
        while marker.try_lock().is_err() {
            assert!(start.elapsed() < Duration::from_secs(1), "surviving helper");
            thread::sleep(Duration::from_millis(10));
        }
    }
    for mode in ["stdout", "stderr", "broken", "stall"] {
        set_mode(mode)?;
        let timeout = if mode == "stall" {
            Duration::from_millis(100)
        } else {
            Duration::from_secs(5)
        };
        let reason = bounded(&mut Command::new(&binary), timeout, 1024)
            .expect_err("invalid child output")
            .to_string();
        match mode {
            "stall" => assert!(reason.contains("timed out"), "{reason}"),
            "broken" => assert!(reason.contains("EOF"), "{reason}"),
            _ => assert!(reason.contains("exceeds 1024"), "{reason}"),
        }
    }
    Ok(())
}
