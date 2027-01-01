//! The viewer inside the `dui` program: what the server answers, that the older HTML galleries
//! are gone, and that the map works on a desktop and a phone. The PATH helper of the source
//! installer is checked here too.
use super::{
    Case, Command, Duration, Path, Result, Value, array, env, fs, interact, json, output, path,
    string, viewer,
};
use std::collections::BTreeSet;

/// The installer adds its folder to the shell's startup file once, unless it is told not to.
fn installer(c: &Case) -> Result {
    let script = r#"eval "$(sed -n '/^append_path_line()/,/^main()/p' "$1" | sed '$d')"
ensure_on_path "$2"
ensure_on_path "$2""#;
    let install = env::current_dir()?.join("scripts/install");
    for (name, opted_out) in [("shell-home", false), ("opted-out-home", true)] {
        let home = c.dir.path().join(name);
        let folder = home.join(".local/bin");
        let mut command = Command::new("sh");
        command
            .args(["-eu", "-c", script, "sh"])
            .args([&install, &folder])
            .env_clear()
            .env("HOME", &home)
            .env("SHELL", "/bin/zsh")
            .env("PATH", "/usr/bin:/bin");
        if opted_out {
            command.env("DUI_NO_MODIFY_PATH", "1");
        }
        output(&mut command)?;
        let startup = home.join(".zshrc");
        if opted_out {
            assert!(!startup.exists(), "{}", startup.display());
        } else {
            let text = fs::read_to_string(startup)?;
            assert_eq!(text.matches(path(&folder)).count(), 1, "{text}");
        }
    }
    Ok(())
}

/// The addresses of the WebAssembly files that a text names.
fn wasm(text: &str, base: &str) -> Result<BTreeSet<String>> {
    let base = url::Url::parse(base)?;
    regex::Regex::new(r"[\w./@~-]+\.wasm\b")?
        .find_iter(text)
        .map(|name| Ok(base.join(name.as_str())?.into()))
        .collect()
}
/// The page, or a script that it loads, names WebAssembly files and the server has them.
fn served_wasm(page: &str, html: &str) -> Result<BTreeSet<String>> {
    let mut files = wasm(html, page)?;
    if files.is_empty() {
        let scripts = regex::Regex::new(r#"(?:src|href)=["']([^"']+\.js)["']"#)?;
        for script in scripts.captures_iter(html) {
            let script = url::Url::parse(page)?.join(&script[1])?;
            files.extend(wasm(&viewer::get(script.as_str())?, script.as_str())?);
        }
    }
    assert!(!files.is_empty(), "the viewer names no WebAssembly file");
    for file in &files {
        let kind = viewer::kind(file)?;
        let kind = kind.split(';').next().unwrap_or_default().trim();
        assert_eq!(kind.to_ascii_lowercase(), "application/wasm", "{file}");
    }
    Ok(files)
}

pub(super) fn check(c: &Case) -> Result<Value> {
    installer(c)?;
    c.toggle()?;
    let report = c.run(&["run", path(&c.site), path(&c.site.join("dui.json"))])?;
    let run = string(&report["output"]);
    assert!(!Path::new(run).join("graph.html").exists());
    let history = c.run(&["history"])?;
    assert!(!Path::new(&c.home("home/.dui/history.html")).exists());
    assert!(history.get("gallery").is_none(), "{history}");

    let mut command = c.command(&[], &["open", "--no-open", run]);
    let (_server, url) = viewer::start(&mut command, Duration::from_secs(15))?;
    assert_eq!(viewer::shell(&url)?, "gpui");
    let runs: Value = serde_json::from_str(&viewer::get(&format!("{url}/archive/runs.json"))?)?;
    assert_eq!(array(&runs).len(), 1, "{runs}");
    let key = string(&runs[0]["key"]);
    let graph = viewer::get(&format!("{url}/archive/graph.json?run={key}"))?;
    let graph: Value = serde_json::from_str(&graph)?;
    let cells = array(&graph["cells"]);
    let shown = cells.iter().find(|cell| cell["image"].is_string());
    let shown = shown.ok_or("no cell has a picture")?;
    for side in ["imageWidth", "imageHeight"] {
        assert!(shown[side].as_u64() > Some(0), "{side}: {}", shown[side]);
    }
    let mut image = url::Url::parse(&url)?.join("/archive/")?;
    image
        .path_segments_mut()
        .map_err(|()| "no path")?
        .pop_if_empty()
        .push(string(&shown["image"]));
    assert_eq!(viewer::file(&format!("{image}?run={key}"))?.0, "image/png");
    let diff = viewer::get(&format!("{url}/api/diff?before={key}&after={key}"))?;
    let diff: Value = serde_json::from_str(&diff)?;
    assert_eq!(diff["summary"]["totalChanged"], 0);

    let files = served_wasm(&url, &viewer::get(&url)?)?;
    let viewports = interact::check(&url, &graph)?;
    Ok(json!({"ok":true,"cells":cells.len(),"wasm":files.len(),"viewports":viewports}))
}
