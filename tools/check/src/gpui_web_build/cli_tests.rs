use super::*;
use std::env;

// Keep process exits and PATH overrides confined to the child test process.
#[test]
fn build_child() -> Result {
    let Some(root) = env::var_os("DUI_TEST_BUILD_ROOT") else {
        return Ok(());
    };
    let flags = env::var("DUI_TEST_FLAG").unwrap_or_default();
    let args: Vec<_> = flags.split_whitespace().map(String::from).collect();
    if let Err(error) = run_at(Path::new(&root), &args) {
        eprintln!("{error}");
        process::exit(1);
    }
    Ok(())
}

#[test]
fn build_commands() -> Result {
    let modes = [
        ("missing", Some("trunk 0.22.2 is required")),
        (
            "trunk",
            Some("trunk 0.22.2 is required; found: trunk 0.0.0"),
        ),
        (
            "wasm-bindgen",
            Some("wasm-bindgen 0.2.130 is required; found: wasm-bindgen 0.0.0"),
        ),
        ("missing-bindgen", None),
        ("flag", None),
        ("environment", None),
        ("failed-build", None),
        ("pages", None),
        ("pages-offline", None),
        ("pages-js", None),
        ("pages-wasm", None),
        ("pages-absolute", None),
        ("unknown", None),
        ("pages-unknown", None),
        ("viewer", None),
        ("viewer-offline", None),
        ("viewer-failed-build", None),
        ("viewer-missing-bridge", None),
        ("viewer-comment", None),
        ("viewer-header", None),
        ("viewer-corrupt", None),
    ];
    let tmp = tempfile::tempdir()?;
    let base = tmp.path().canonicalize()?;
    let fake = base.join(format!("fake{}", env::consts::EXE_SUFFIX));
    assert!(
        Command::new("rustc")
            .args(["--edition=2024", "src/gpui_web_build/fake_tool.rs", "-o"])
            .arg(&fake)
            .status()?
            .success()
    );
    for (mode, diagnostic) in modes {
        let checkout = base.join(mode);
        let root = checkout.join("adapters/render-gpui");
        let demo = checkout.join("site/demo");
        fs::create_dir_all(&demo)?;
        fs::write(demo.join("index.html"), "previous")?;
        let stale = demo.join("old.wasm");
        fs::write(&stale, "stale")?;
        let original = root.join("target/web/original.wasm");
        let bin = root.join("bin");
        fs::create_dir_all(&bin)?;
        for tool in ["trunk", "wasm-bindgen"] {
            if mode != "missing" && !(mode == "missing-bindgen" && tool == "wasm-bindgen") {
                fs::copy(
                    &fake,
                    bin.join(format!("{tool}{}", env::consts::EXE_SUFFIX)),
                )?;
            }
        }
        fs::create_dir_all(root.join("target/web"))?;
        fs::create_dir(root.join("evidence"))?;
        let old = root.join("target/web/index.html");
        let report = root.join("evidence/web-build.json");
        fs::write(&original, "original")?;
        fs::write(&old, "old")?;
        fs::write(&report, "prior")?;
        let mut child = Command::new(env::current_exe()?);
        child
            .args([
                "--exact",
                "gpui_web_build::cli_tests::build_child",
                "--nocapture",
            ])
            .current_dir(&base)
            .env("PATH", &bin)
            .env("DUI_TEST_BUILD_ROOT", &root)
            .env("FAKE_MODE", mode)
            .env_remove("DUI_TEST_FLAG")
            .env_remove("CARGO_NET_OFFLINE");
        let flags = match mode {
            "viewer-offline" => "--viewer --offline",
            m if m.starts_with("viewer") => "--viewer",
            "flag" => "--offline",
            "pages-offline" => "--pages --offline",
            "unknown" => "--unknown",
            "pages-unknown" => "--pages --unknown",
            m if m.starts_with("pages") => "--pages",
            _ => "",
        };
        child.env("DUI_TEST_FLAG", flags);
        if mode == "environment" {
            child.env("CARGO_NET_OFFLINE", "true");
        }
        let child = child
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let stage = root.join(format!("target/.web-build-{}", child.id()));
        let output = child.wait_with_output()?;

        assert_eq!(fs::read_to_string(report)?, "prior");
        assert!(!stage.exists());
        let web = root.join("target/web");
        let viewer_success = matches!(mode, "viewer" | "viewer-offline");
        if viewer_success {
            assert!(output.status.success(), "{mode}: {output:?}");
            assert!(!original.exists());
            assert_eq!(fs::read_dir(&web)?.count(), 4);
            assert_eq!(viewer(&web)?.0, "dui-render-gpui-web-b2_bg.wasm");
        } else {
            assert_eq!(fs::read_to_string(old)?, "old");
            assert_eq!(fs::read_to_string(original)?, "original");
            assert_eq!(fs::read_dir(&web)?.count(), 2);
        }
        if matches!(mode, "pages" | "pages-offline") {
            assert!(output.status.success(), "{output:?}");
            assert!(!stale.exists());
            let (name, _) = viewer(&demo)?;
            assert_eq!(name, "dui-render-gpui-web-b2_bg.wasm");
        } else {
            assert_eq!(fs::read_to_string(demo.join("index.html"))?, "previous");
            assert_eq!(fs::read_to_string(stale)?, "stale");
            assert_eq!(fs::read_dir(&demo)?.count(), 2);
        }
        if mode.ends_with("unknown") {
            assert_eq!(output.status.code(), Some(1), "{output:?}");
            assert!(String::from_utf8_lossy(&output.stderr).contains("usage: gpui-web-build"));
            assert!(!root.join("trunk.probe").exists());
            assert!(!root.join("argv").exists());
            continue;
        }
        if let Some(message) = diagnostic {
            assert_eq!(output.status.code(), Some(2), "{mode}: {output:?}");
            assert!(
                String::from_utf8_lossy(&output.stderr).contains(message),
                "{output:?}"
            );
            assert!(!root.join("argv").exists());
            continue;
        }
        if mode == "viewer-failed-build"
            || !(mode.starts_with("pages") || mode.starts_with("viewer"))
        {
            assert_eq!(output.status.code(), Some(23), "{mode}: {output:?}");
        } else if !viewer_success && !matches!(mode, "pages" | "pages-offline") {
            assert_eq!(output.status.code(), Some(1), "{mode}: {output:?}");
        }
        assert!(root.join("trunk.probe").exists());
        assert_eq!(
            root.join("wasm-bindgen.probe").exists(),
            mode != "missing-bindgen"
        );
        let offline = matches!(
            mode,
            "flag" | "environment" | "pages-offline" | "viewer-offline"
        );
        let mut args = vec![
            "build",
            "--release",
            "--locked",
            "--cargo-profile",
            "release-wasm",
            "--public-url",
            "./",
        ];
        if offline {
            args.push("--offline");
        }
        let dist = stage.join("web");
        args.extend(["--dist", dist.to_str().expect("UTF-8 path")]);
        assert_eq!(fs::read_to_string(root.join("argv"))?, args.join("\n"));
        assert_eq!(
            fs::read_to_string(root.join("offline"))?,
            if offline { "true" } else { "" }
        );
    }
    Ok(())
}
