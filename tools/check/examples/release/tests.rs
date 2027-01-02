use super::*;
use sha2::{Digest, Sha256};
use tempfile::tempdir;

fn inputs(dir: &Path, v: &str) -> Result<Options> {
    for (t, digit) in TARGETS.into_iter().zip(["A", "B", "C"]) {
        let name = format!("dui-{v}-{t}.tar.gz");
        fs::write(
            dir.join(format!("{name}.sha256")),
            format!("{}  {name}\n", digit.repeat(64)),
        )?;
    }
    Ok(Options::from([
        ("version".into(), v.into()),
        ("checksum-dir".into(), dir.display().to_string()),
    ]))
}

// Use Cargo's reported path even with custom targets or profiles.
fn release_cli() -> Result<Command> {
    let messages = output(
        Command::new(env!("CARGO"))
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .args([
                "build",
                "--locked",
                "--offline",
                "--example",
                "release",
                "--message-format=json",
            ]),
    )?;
    for line in messages.lines() {
        let message: serde_json::Value = serde_json::from_str(line)?;
        if message["target"]["name"] == "release"
            && let Some(path) = message["executable"].as_str()
        {
            return Ok(Command::new(path));
        }
    }
    Err("Cargo did not report the release example executable".into())
}

#[test]
fn formula_matches_original_and_ruby() -> Result {
    let d = tempdir()?;
    let mut opts = inputs(d.path(), "0.2.1")?;
    let text = formula(&opts)?;
    opts.insert("version".into(), "v0.2.1".into());
    assert_eq!(formula(&opts)?, text);
    assert_eq!(
        format!("{:x}", Sha256::digest(&text)),
        "a79285a6fba76b98f6820e1d2ee071c9e01c01fbfa7b469a310021c7ed76927d"
    );
    let path = d.path().join("Formula/dui.rb");
    run(release_cli()?.current_dir(d.path()).args([
        "formula",
        "--version",
        "v0.2.1",
        "--checksum-dir",
        ".",
        "--out",
        "Formula/dui.rb",
    ]))?;
    assert_eq!(fs::read_to_string(&path)?, text);
    for (target, hash) in [
        ("aarch64-apple-darwin", "a"),
        ("x86_64-apple-darwin", "b"),
        ("x86_64-unknown-linux-gnu", "c"),
    ] {
        assert!(
            text.contains(&format!(
                r#"dui-0.2.1-{target}.tar.gz"
      sha256 "{}""#,
                hash.repeat(64)
            )),
            "{target}"
        );
    }
    if Command::new("ruby")
        .arg("--version")
        .output()
        .is_ok_and(|out| out.status.success())
    {
        assert!(output(Command::new("ruby").arg("-wc").arg(path))?.contains("Syntax OK"));
    }
    Ok(())
}

#[test]
fn reject_missing_or_invalid_targets() -> Result {
    let d = tempdir()?;
    let mut opts = inputs(d.path(), "0.2.1")?;
    let path = d
        .path()
        .join("dui-0.2.1-x86_64-unknown-linux-gnu.tar.gz.sha256");
    opts.insert("repo".into(), "bad repo".into());
    assert!(formula(&opts).is_err());
    opts.remove("repo");
    fs::write(&path, "not-a-sha256")?;
    assert!(formula(&opts).is_err());
    fs::remove_file(path)?;
    assert!(formula(&opts).is_err());
    Ok(())
}

#[test]
fn checksums() {
    let hash = "a".repeat(64);
    for s in [
        "".into(),
        "a".repeat(63),
        "g".repeat(64),
        format!("{hash}  wrong"),
        format!("{hash}\n{hash}"),
    ] {
        assert!(checksum(&s, "ok").is_err());
    }
    for s in [hash.clone(), format!("{hash} *dir/ok\r\n")] {
        assert_eq!(checksum(&s, "ok").expect("valid"), hash)
    }
}

#[test]
fn versions_and_channels() {
    for v in ["", "vv0.2.1", "0.2", "0.2.1\"; puts \"pwn", "0.01.0"] {
        assert!(version(v).is_err())
    }
    for v in ["0.2.1", "0.2.1-rc.1", "0.2.1-dev+925607a969f4"] {
        assert_eq!(version(&format!("v{v}")).expect("version"), v)
    }
    for tag in [
        "v0.2.1+test",
        "v0.2.2",
        "v0.2.2-rc.1",
        "v0.2.2-nightly.20261221.1",
        "v0.2.1-rc.01",
        "v0.2.1-rc.1+test",
        "v0.2.1-nightly.20260230.1",
        "v0.2.1-beta.1",
        "v0.2.1-rc",
        "0.2.1",
        "v0.2.1-nightly.21000229.1",
    ] {
        assert!(channel(tag, "0.2.1").is_err(), "{tag}")
    }
    assert!(channel("v0.2.1-nightly.20000229.1", "0.2.1").is_ok());
}

#[test]
fn release_notes_require_the_exact_dated_section() -> Result {
    let notes = "## [Unreleased]\n\n## [v0.0.10] - 2027-01-01\nPreview\n### Added\n- One\n\n## [v0.0.1] - 2026-12-01\nOld\n[Unreleased]: link";
    assert_eq!(
        release_notes(notes, "v0.0.10")?,
        "Preview\n### Added\n- One\n"
    );
    assert_eq!(release_notes(notes, "v0.0.1")?, "Old\n");
    assert!(release_notes(notes, "v0.0.2").is_err());
    assert!(release_notes("## [v0.0.1] - 2027-01-01\n\n## Older", "v0.0.1").is_err());
    Ok(())
}

#[test]
fn manual_dispatch_defaults_to_preview() -> Result {
    let d = tempdir()?;
    fs::create_dir_all(d.path().join("dist/assets"))?;
    let out = d.path().join("output");
    run(release_cli()?
        .current_dir(d.path())
        .env_clear()
        .env("EVENT_NAME", "workflow_dispatch")
        .env("INPUT_TAG", "v0.2.1")
        .env("GITHUB_OUTPUT", &out)
        .args(["assets", "0.2.1"]))?;
    assert_eq!(
        fs::read_to_string(out)?,
        "version=0.2.1\ntag=v0.2.1\npublish=false\nchannel=preview\n"
    );
    assert_eq!(
        format!(
            "{:x}",
            Sha256::digest(fs::read(d.path().join("dist/assets/install.sh"))?)
        ),
        "6101558d6a2a2099c583976fc991ac70025c3c4ea63ca6bd44128e6e7a3929a8"
    );
    Ok(())
}

// Only the copy process opens the executable for writing. A concurrent
// test may inherit a writer for the source, which is never executed.
#[cfg(unix)]
fn stand_in(path: &Path, body: &str) -> Result {
    use std::os::unix::fs::PermissionsExt;
    let source = path.with_extension("source");
    fs::write(&source, format!("#!/bin/sh\n{body}\n"))?;
    fs::set_permissions(&source, fs::Permissions::from_mode(0o755))?;
    run(Command::new("cp").arg("-p").arg(&source).arg(path))?;
    fs::remove_file(source)?;
    Ok(())
}

#[cfg(unix)]
#[test]
fn piped_installers_fetch_the_named_archive() -> Result {
    for (kind, tag) in [
        ("stable", "v0.2.1"),
        ("rc", "v0.2.1-rc.1"),
        ("nightly", "v0.2.1-nightly.20261221.1"),
    ] {
        assert_eq!(channel(tag, "0.2.1")?, kind);
        let v = if kind == "stable" {
            "0.2.1"
        } else {
            "0.2.1-dev+abc123456789"
        };
        let d = tempdir()?;
        let root = d.path();
        let mut opts = inputs(root, v)?;
        opts.insert("tag".into(), tag.into());
        let name = format!("dui-{v}-aarch64-apple-darwin");
        let url = format!("https://github.com/de-novo/dui/releases/download/{tag}/{name}.tar.gz");
        assert!(formula(&opts)?.contains(&url));
        fs::create_dir(root.join(&name))?;
        fs::write(root.join(&name).join("dui"), "fixture")?;
        let archive = format!("{name}.tar.gz");
        run(Command::new("tar")
            .current_dir(root)
            .args(["-czf", &archive, &name]))?;
        fs::write(
            root.join(format!("{archive}.sha256")),
            format!(
                "{:x}  {archive}\n",
                Sha256::digest(fs::read(root.join(&archive))?)
            ),
        )?;
        for (file, body) in [
            (
                "uname",
                r#"if [ "$1" = -m ]; then echo "${CPU:-arm64}"; else echo "${OS:-Darwin}"; fi"#,
            ),
            (
                "curl",
                r#"while [ "$1" != -o ]; do shift; done
if [ "$3" = -w ]; then
    echo "$5" >> urls
    cp installer "$2"
    echo "${HTTP_STATUS:-200}"
    exit 0
fi
echo "$3" >> urls
cp "${3##*/}" "$2""#,
            ),
        ] {
            stand_in(&root.join(file), body)?;
        }
        let script = root.join("installer");
        fs::write(&script, installer(v, tag)?)?;
        let bootstrap = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/install");
        let mut command = Command::new("sh");
        command
            .current_dir(root)
            .env_clear()
            .env("PATH", format!("{}:{}", root.display(), env::var("PATH")?))
            .env("HOME", root)
            .env("DUI_INSTALL_DIR", root);
        let latest = "https://github.com/de-novo/dui/releases/latest/download/install.sh";
        let prefix = if kind == "stable" {
            command.arg(&bootstrap);
            format!("{latest}\n")
        } else {
            command.stdin(fs::File::open(script)?);
            String::new()
        };
        run(&mut command)?;
        assert_eq!(
            fs::read_to_string(root.join("urls"))?,
            format!("{prefix}{url}.sha256\n{url}\n")
        );
        assert_eq!(fs::read_to_string(root.join("dui"))?, "fixture");
        if kind == "stable" {
            stand_in(&root.join("git"), "echo source >> urls; exit 1")?;
            fs::write(root.join(&archive), "changed")?;
            let failed = command.output()?;
            assert!(!failed.status.success());
            assert!(String::from_utf8(failed.stderr)?.contains("checksum mismatch"));
            assert_eq!(fs::read_to_string(root.join("dui"))?, "fixture");
            assert!(!fs::read_to_string(root.join("urls"))?.contains("source"));
            stand_in(&root.join("getconf"), r#"echo "$LIBC""#)?;
            for (libc, expected) in [
                ("glibc 2.38", "source\n"),
                ("musl", "source\n"),
                ("glibc 2.39", latest),
                ("glibc 2.40", latest),
            ] {
                fs::write(root.join("urls"), "")?;
                let result = command
                    .env("OS", "Linux")
                    .env("CPU", "x86_64")
                    .env("LIBC", libc)
                    .env("HTTP_STATUS", "503")
                    .output()?;
                assert!(!result.status.success());
                assert_eq!(
                    fs::read_to_string(root.join("urls"))?.trim(),
                    expected.trim()
                );
            }
            command.env_remove("OS");
            for (cpu, status, expected) in [
                ("arm64", "404", format!("{latest}\nsource\n")),
                ("arm64", "503", format!("{latest}\n")),
                ("unsupported", "200", "source\n".to_owned()),
            ] {
                fs::write(root.join("urls"), "")?;
                let result = command
                    .env("CPU", cpu)
                    .env("HTTP_STATUS", status)
                    .output()?;
                assert!(!result.status.success());
                assert_eq!(fs::read_to_string(root.join("urls"))?, expected);
            }
        }
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn local_installer_checks_the_archive_before_replacing_either_binary() -> Result {
    let d = tempdir()?;
    let root = d.path();
    let name = "dui-0.2.1-aarch64-apple-darwin";
    let archive = format!("{name}.tar.gz");
    fs::create_dir(root.join(name))?;
    for bin in ["dui", "dui-desktop"] {
        fs::write(root.join(name).join(bin), bin)?;
    }
    run(Command::new("tar")
        .current_dir(root)
        .args(["-czf", &archive, name]))?;
    fs::write(
        root.join(format!("{archive}.sha256")),
        format!(
            "{:x}  {archive}\n",
            Sha256::digest(fs::read(root.join(&archive))?)
        ),
    )?;
    fs::write(root.join("install.sh"), installer("0.2.1", "v0.2.1")?)?;
    stand_in(
        &root.join("uname"),
        r#"if [ "$1" = -m ]; then echo arm64; else echo Darwin; fi"#,
    )?;
    let home = tempdir()?;
    let mut install = Command::new("sh");
    install
        .current_dir(home.path())
        .env_clear()
        .env("HOME", home.path())
        .env("PATH", format!("{}:{}", root.display(), env::var("PATH")?))
        .env("DUI_NO_MODIFY_PATH", "1")
        .arg(root.join("install.sh"));
    run(&mut install)?;
    fs::write(root.join(&archive), "changed")?;
    let failed = install.output()?;
    assert!(!failed.status.success());
    assert!(String::from_utf8(failed.stderr)?.contains("checksum mismatch"));
    for bin in ["dui", "dui-desktop"] {
        assert_eq!(
            fs::read_to_string(home.path().join(".local/bin").join(bin))?,
            bin
        );
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn installer_preserves_existing_binary_and_selects_viewer_dependencies() -> Result {
    let d = tempdir()?;
    let root = d.path();
    let tool = root.join("fixture");
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/release/install_fixture.rs");
    run(Command::new("rustc")
        .arg("--edition=2024")
        .arg(src)
        .arg("-o")
        .arg(&tool))?;
    let node = output(Command::new("node").args(["-p", "process.execPath"]))?;
    for name in ["git", "npm", "rustc", "cargo", "node", "curl"] {
        fs::hard_link(&tool, root.join(name))?;
    }
    let read = |name: &str| fs::read_to_string(root.join(name));
    let install =
        |mode: &str, version: &str, flags: &[(&str, &str)]| -> Result<std::process::Output> {
            stand_in(&root.join("candidate"), &format!("echo '{version}'"))?;
            fs::write(root.join("npm-calls"), "")?;
            Ok(Command::new("sh")
                .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/install"))
                .env_clear()
                .env("HOME", root)
                .env("PATH", format!("{}:{}", root.display(), env::var("PATH")?))
                .env("TEST_NODE", node.trim())
                .env("DUI_TAG", "example")
                .env("DUI_INSTALL_DIR", root)
                .env("DUI_NO_MODIFY_PATH", "1")
                .env("DUI_VIEWER_ONLY", mode)
                .envs(flags.iter().copied())
                .output()?)
        };
    let regular = r#"{"name":"dui"}"#;
    fs::write(root.join("dui"), "original")?;
    let failed = install("0", regular, &[("TEST_PREPARE_FAILURE", "1")])?;
    assert!(!failed.status.success());
    assert!(String::from_utf8(failed.stderr)?.contains("DUI_GPUI_WEB_DIR"));
    assert_eq!(read("dui")?, "original");
    for version in [
        regular,
        r#"{"name":"dui","sourceEdit":true}"#,
        r#"{"name":"dui","sourceEdit":"false"}"#,
    ] {
        let out = install("1", version, &[])?;
        assert!(!out.status.success());
        assert!(String::from_utf8(out.stderr)?.contains("does not confirm a viewer-only build"));
        assert_eq!(read("dui")?, "original");
    }
    assert!(!install("invalid", "{}", &[])?.status.success());
    assert_eq!(read("dui")?, "original");
    assert!(
        install("1", r#"{"name":"dui","sourceEdit":false}"#, &[])?
            .status
            .success()
    );
    assert!(read("dui")?.contains("\"sourceEdit\":false"));
    assert!(read("args")?.contains("-p dui --no-default-features"));
    let web = ("DUI_GPUI_WEB_DIR", root.to_str().ok_or("path")?);
    let canvas = ("DUI_EMBED_CANVAS", "1");
    let legacy = ("TEST_LEGACY_CANVAS", "1");
    for (flags, embed, extra) in [
        (vec![web], true, false),
        (vec![web, canvas], true, false),
        (vec![], true, false),
        (vec![legacy, web], true, false),
        (vec![legacy, web, canvas], true, true),
        (vec![legacy], false, true),
        (vec![legacy, web, ("TEST_BUILD_RS", "legacy")], true, true),
    ] {
        let out = install("0", regular, &flags)?;
        let stderr = String::from_utf8(out.stderr)?;
        assert!(out.status.success(), "{stderr}");
        assert!(!read("args")?.contains("--no-default-features"));
        assert_eq!(
            read("npm-calls")?,
            if extra {
                "ci --include=dev\nci --prefix apps/canvas\n"
            } else {
                "ci --include=dev\n"
            }
        );
        assert_eq!(read("embed-gpui")?, if embed { "1" } else { "" });
        if flags == [web] {
            assert!(!stderr.contains("Canvas"))
        }
        assert_eq!(stderr.contains("Canvas fallback"), !embed);
    }
    Ok(())
}
