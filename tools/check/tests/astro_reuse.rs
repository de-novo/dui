//! Exercise the shipped Astro extraction protocol in one-shot and worker modes.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]

use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;
const INDEX: &str = "src/pages/index.astro";
const BLOG: &str = "src/pages/blog/index.astro";
const POST: &str = "src/pages/blog/post.astro";
const LAYOUT: &str = "src/layouts/Base.astro";
const ABOUT: &str = "src/pages/about.astro";
const DIST: &str = "dist/blog/post/index.html";
const CSS: &str = "src/styles/site.css";

fn html(heading: &str, extra: &str) -> String {
    format!(
        "<!doctype html><html><head><title>Document</title></head><body><main><h1>{heading}</h1>{extra}</main><footer>Shared footer phrase</footer></body></html>"
    )
}
fn setup(project: &Path) -> Result {
    for (file, body) in [
        ("package.json", r#"{"dependencies":{"astro":"^7.0.0"}}"#),
        (
            LAYOUT,
            "<html><body><main><slot /></main><footer>Shared footer phrase</footer></body></html>\n",
        ),
        (
            INDEX,
            "---\nimport Base from '../layouts/Base.astro';\n---\n<Base><h1>Mingalaba</h1><a href=\"/blog\">Blog</a></Base>\n",
        ),
        (
            BLOG,
            "---\nimport Base from '../../layouts/Base.astro';\n---\n<Base><h1>Blog index</h1><a href=\"/blog/post\">Post</a></Base>\n",
        ),
        (
            POST,
            "---\nimport Base from '../../layouts/Base.astro';\n---\n<Base><h1>Post title</h1><p>Post body</p></Base>\n",
        ),
        (
            ABOUT,
            "---\nconst title = \"About title\";\n---\n<h1>{title}</h1>\n",
        ),
        ("src/pages/[slug].astro", "<h1>Dynamic title</h1>\n"),
        ("src/pages/notes.md", "# Notes heading\n"),
        (CSS, "body { color: #111; }\n"),
        (
            "dist/index.html",
            &html("Mingalaba", r#"<a href="/blog">Blog</a>"#),
        ),
        (
            "dist/blog/index.html",
            &html("Blog index", r#"<a href="/blog/post">Post</a>"#),
        ),
        (DIST, &html("Post title", "<p>Post body</p>")),
        ("dist/about/index.html", &html("About title", "")),
    ] {
        let path = project.join(file);
        fs::create_dir_all(path.parent().ok_or("missing parent")?)?;
        fs::write(path, body)?;
    }
    Ok(())
}

fn adapter() -> Command {
    let mut cmd = Command::new("node");
    cmd.arg("--experimental-strip-types").arg(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../adapters/vite/astro-model.mts"
    ));
    cmd
}

fn worker(project: &Path, state: &Value) -> Result {
    struct Worker(std::process::Child);
    impl Drop for Worker {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let mut child = Worker(
        adapter()
            .arg("--worker")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?,
    );
    let mut input = child.0.stdin.take().ok_or("missing worker stdin")?;
    let output = child.0.stdout.take().ok_or("missing worker stdout")?;
    let (send, receive) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(output).lines() {
            if send.send(line).is_err() {
                break;
            }
        }
    });
    for (heading, change, mode) in [
        ("Post title", CSS, "incremental"),
        ("Post rebuilt", DIST, "full"),
    ] {
        fs::write(project.join(DIST), html(heading, "<p>Post body</p>"))?;
        writeln!(
            input,
            "{}",
            json!({"project":project,"state":state,"reuse":true,"changed":[change]})
        )?;
        let line = receive.recv_timeout(Duration::from_secs(20))??;
        let reply: Value = serde_json::from_str(&line)?;
        assert_eq!(reply["mode"], mode);
        if change == CSS {
            assert_eq!(reply["empty"], true);
        } else {
            assert!(reply["model"].to_string().contains(heading));
        }
    }
    Ok(())
}

#[test]
fn page_reuse_and_full_fallbacks() -> Result {
    let temp = tempfile::tempdir()?;
    let project = temp.path().join("project");
    setup(&project)?;
    let state = temp.path().join("state.json");
    let run = |args: &[&str]| -> Result<Value> {
        let mut cmd = adapter();
        cmd.arg(&project).args(args);
        if state.exists() {
            cmd.arg(&state);
        }
        let out = cmd.output()?;
        assert!(
            out.status.success(),
            "{args:?}: {} {}",
            String::from_utf8_lossy(&out.stderr),
            String::from_utf8_lossy(&out.stdout)
        );
        Ok(serde_json::from_slice(&out.stdout)?)
    };
    let cold = run(&[])?;
    assert_eq!(cold["mode"], "full");
    assert_eq!(cold["reusedFiles"], json!([]));
    let source = &cold["sourceState"];
    assert_eq!(source["reuse"]["clean"], true);
    let routes = source["reuse"]["routes"]
        .as_array()
        .ok_or("missing routes")?
        .iter()
        .map(|r| &r["route"])
        .collect::<Vec<_>>();
    assert_eq!(json!(routes), json!(["/", "/about", "/blog", "/blog/post"]));
    fs::write(&state, serde_json::to_vec(source)?)?;
    let again = run(&[])?;
    assert_eq!(again["model"], cold["model"]);
    for key in ["files", "reuse"] {
        assert_eq!(again["sourceState"][key], source[key]);
    }
    let changed = |file: &str| run(&["--reuse", "--changed", file]);
    let full = |file: &str| -> Result<String> {
        let actual = changed(file)?;
        assert_eq!(actual["mode"], "full", "{file}");
        assert_eq!(actual["reusedFiles"], json!([]));
        assert_eq!(actual["model"], run(&[])?["model"], "{file}");
        Ok(actual["model"].to_string())
    };
    let edit = |path: &str, from: &str, to: &str| -> Result<String> {
        let file = project.join(path);
        let before = fs::read_to_string(&file)?;
        assert!(before.contains(from));
        fs::write(file, before.replace(from, to))?;
        Ok(before)
    };
    let original = edit(INDEX, "Mingalaba", "Mingalaba saved")?;
    let page = changed(INDEX)?;
    assert_eq!(page["mode"], "incremental");
    assert_eq!(page["empty"], false);
    assert_eq!(page["parsedFiles"], json!(["dist/index.html", INDEX]));
    let reused = page["reusedFiles"]
        .as_array()
        .ok_or("missing reused files")?;
    for (file, expected) in [
        (POST, true),
        (DIST, true),
        (INDEX, false),
        ("dist/index.html", false),
    ] {
        assert_eq!(reused.contains(&json!(file)), expected, "{file}");
    }
    let hash = source["files"][INDEX]["sha256"]
        .as_str()
        .ok_or("missing index hash")?;
    assert_eq!(page["sourceState"]["files"][INDEX]["sha256"], hash);
    assert!(page["component"].to_string().contains("Mingalaba saved"));
    let warm = run(&[])?;
    assert_eq!(warm["mode"], "full");
    for text in ["Mingalaba saved", "Post title"] {
        assert!(warm["model"].to_string().contains(text));
    }
    for (file, from, to, required, absent) in [
        (
            LAYOUT,
            "Shared footer phrase",
            "Shared footer changed",
            Some("Shared footer changed"),
            Some("Shared footer phrase"),
        ),
        (
            POST,
            "</Base>",
            "<p>Extra paragraph</p></Base>",
            Some("intentionally hidden"),
            None,
        ),
        (
            ABOUT,
            "About title",
            "About renamed",
            Some("intentionally hidden"),
            Some("About renamed"),
        ),
        (
            "src/pages/[slug].astro",
            "Dynamic title",
            "Dynamic renamed",
            None,
            None,
        ),
        (
            "src/pages/notes.md",
            "Notes heading",
            "Notes changed",
            None,
            None,
        ),
    ] {
        let before = edit(file, from, to)?;
        let model = full(file)?;
        if let Some(text) = required {
            assert!(model.contains(text), "{file}");
        }
        if let Some(text) = absent {
            assert!(!model.contains(text), "{file}");
        }
        fs::write(project.join(file), before)?;
    }
    edit(CSS, "#111", "#222")?;
    let css = changed(CSS)?;
    assert_eq!(css["parsedFiles"], json!([]));
    assert_eq!(css["sourceState"]["files"][INDEX]["sha256"], hash);
    for reply in [css, run(&["--reuse", "--changed="])?] {
        assert_eq!(reply["mode"], "incremental");
        assert_eq!(reply["empty"], true);
    }
    fs::write(project.join(INDEX), original.replace(">Blog<", ">Journal<"))?;
    let blog = edit(BLOG, ">Post<", ">Entry<")?;
    full(&format!("{INDEX},{BLOG}"))?;
    fs::write(project.join(INDEX), original)?;
    fs::write(project.join(BLOG), blog)?;
    edit(DIST, "Post title", "Post rebuilt")?;
    let rebuilt = changed(DIST)?;
    assert_eq!(rebuilt["reusedFiles"], json!([]));
    assert!(!rebuilt["model"].to_string().contains("Post title"));
    for reply in [rebuilt, run(&["--reuse", "--changed="])?] {
        assert_eq!(reply["mode"], "full");
        assert!(reply["model"].to_string().contains("Post rebuilt"));
    }
    worker(&project, source)
}
