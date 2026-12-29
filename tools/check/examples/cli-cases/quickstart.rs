//! Run the commands of the README with the default install and with the build of this checkout,
//! each in a home of its own.
use super::{
    BTreeSet, Case, Command, Duration, OsString, Path, PathBuf, Result, Value, array, copy, env,
    finish, fs, json, output,
    page::{Page, VIEWPORTS},
    png_size, show, string, viewer,
};

#[derive(Debug, PartialEq)]
struct Recipe {
    manifest: Value,
    /// Print the version, map the app, open the map.
    first: Vec<Vec<String>>,
    /// Map a finished build.
    built: Vec<Vec<String>>,
}

/// The code block after a `quickstart` marker.
fn block<'a>(markdown: &'a str, name: &str, language: &str) -> Result<&'a str> {
    let marker = format!("<!-- quickstart:{name} -->\n```{language}\n");
    let parts: Vec<_> = markdown.split(&marker).collect();
    let [_, rest] = parts[..] else {
        return Err(format!("missing or repeated {name}").into());
    };
    let (text, _) = rest.split_once("\n```").ok_or("an open code block")?;
    ensure!(!text.is_empty(), "{name} is empty");
    Ok(text)
}
fn commands(markdown: &str, name: &str) -> Result<Vec<Vec<String>>> {
    let command = |line: &str| {
        let mut words = line.split_whitespace().map(str::to_owned);
        ensure!(words.next().as_deref() == Some("dui"), "{name}: {line}");
        Ok(words.collect())
    };
    block(markdown, name, "sh")?.lines().map(command).collect()
}
fn recipe(markdown: &str) -> Result<Recipe> {
    Ok(Recipe {
        manifest: serde_json::from_str(block(markdown, "manifest", "json")?)?,
        first: commands(markdown, "first-run")?,
        built: commands(markdown, "static")?,
    })
}

/// The version of a release install is its tag. A development build names its commit.
fn version(printed: &Value, installed: bool) -> Result {
    assert_eq!(printed["name"], "dui");
    let version = printed["version"].as_str().ok_or("no version")?;
    let tag = printed["tag"].as_str();
    assert!(tag.is_some() || printed["tag"].is_null(), "{printed}");
    if installed {
        let stable = output(Command::new("sh").args(["scripts/install", "--print-ref"]))?;
        let stable = Some(stable.trim()).filter(|name| *name != "main");
        assert_eq!(tag, stable, "installed release");
    } else if let Some(tag) = tag {
        let tags = output(Command::new("git").args(["tag", "--points-at", "HEAD"]))?;
        assert!(tags.lines().any(|name| name == tag), "{tag} is not HEAD");
    } else {
        let head = output(Command::new("git").args(["rev-parse", "--short=12", "HEAD"]))?;
        let suffix = format!("-dev+{}", head.trim());
        assert!(version.ends_with(&suffix), "{version} is not {suffix}");
    }
    Ok(())
}

/// The server has exactly the captured pictures, unchanged, and the map opens.
fn opened(url: &str, archive: &Path, images: &BTreeSet<&str>) -> Result {
    let runs = viewer::read(&format!("{url}/archive/runs.json"))?;
    assert_eq!(array(&runs).len(), 1, "{runs}");
    let query = viewer::query(&[("run", string(&runs[0]["key"]))]);
    let graph = viewer::read(&format!("{url}/archive/graph.json?{query}"))?;
    let served = array(&graph["cells"]).iter();
    let served: BTreeSet<_> = served.filter_map(|cell| cell["image"].as_str()).collect();
    assert_eq!(served, *images);
    assert!(!images.is_empty(), "no picture");
    for name in images {
        let (_, bytes) = viewer::file(&format!("{url}/archive/{name}?{query}"))?;
        assert!(bytes == fs::read(archive.join(name))?, "{name} changed");
        png_size(&bytes)?;
    }
    Page::map(url, (VIEWPORTS[0].0, VIEWPORTS[0].1), None)?;
    Ok(())
}

/// Follow the steps in a folder that has a manifest.
fn follow(binary: &Path, installed: bool, folder: &Path, steps: [&[String]; 3]) -> Result<Value> {
    let c = Case::new(binary.to_owned())?;
    let command = |home: &str, args: &[&str]| {
        let mut command = c.command(&[("HOME", &c.home(home))], args);
        command.current_dir(folder);
        command
    };
    let run = |home: &str, args: &[&str]| -> Result<Value> {
        let printed = finish(&mut command(home, args), Some(Duration::from_secs(120)))?;
        let text = String::from_utf8_lossy(&printed.stderr);
        ensure!(printed.status.success(), "{args:?}: {text}");
        Ok(serde_json::from_slice(&printed.stdout)?)
    };
    let steps = steps.map(|step| step.iter().map(String::as_str).collect::<Vec<_>>());
    let [print, map, open] = steps;
    for home in ["plan", "captured"] {
        fs::create_dir(c.dir.path().join(home))?;
    }
    let printed = run("plan", &print)?;
    version(&printed, installed)?;
    // The default path never starts a browser, so it only plans the cells.
    let planned = run("plan", &map)?;
    let cells = array(&planned["cells"]);
    assert!(!cells.is_empty(), "{planned}");
    for cell in cells {
        assert_eq!(cell["status"], "unverified", "{cell}");
        assert_eq!(cell["reason"], "not-rendered", "{cell}");
        assert!(cell["image"].as_str().is_none_or(str::is_empty), "{cell}");
    }
    // The capture has a home of its own, so the viewer lists only this run.
    let mut capture = map;
    capture.push("--capture");
    let report = run("captured", &capture)?;
    let cells = array(&report["cells"]);
    assert!(!cells.is_empty(), "{report}");
    let mut images = BTreeSet::new();
    for cell in cells {
        assert_eq!(cell["status"], "verified", "{cell}");
        let tree = cell["observation"]["renderTree"].as_array();
        assert!(tree.is_some_and(|tree| !tree.is_empty()), "{cell}");
        images.insert(cell["image"].as_str().ok_or("no picture")?);
    }
    let (_server, lines) = viewer::lines(&mut command("captured", &open))?;
    let line = lines.recv_timeout(Duration::from_secs(15))?;
    let address = regex::Regex::new(r"^http://127\.0\.0\.1:\d+/?$")?;
    assert!(
        address.is_match(&line),
        "the first line is no address: {line}"
    );
    let archive = Path::new(string(&report["output"]));
    opened(line.trim_end_matches('/'), archive, &images)?;
    Ok(json!({"version":printed["version"],"cells":cells.len()}))
}

pub(super) fn check(args: &[OsString]) -> Result<Value> {
    let [installed, development] = args else {
        return Err("pass the default-installed and the development dui".into());
    };
    let guide = recipe(&fs::read_to_string("README.md")?)?;
    for name in ["README.ko.md", "README.zh-CN.md"] {
        let translated = recipe(&fs::read_to_string(name)?)?;
        assert_eq!(translated, guide, "{name}: other steps");
    }
    let [print, map, open] = &guide.first[..] else {
        return Err("expected to print the version, map and open".into());
    };
    let [built] = &guide.built[..] else {
        return Err("expected one command for a finished build".into());
    };
    let root = tempfile::tempdir()?;
    let app = root.path().join("app");
    let fixture = env::current_dir()?.join("fixtures/toggle");
    copy(&fixture, &app)?;
    super::link(
        &fixture.join("node_modules").canonicalize()?,
        &app.join("node_modules"),
    )?;
    fs::write(app.join("dui.json"), guide.manifest.to_string())?;
    show(
        Command::new(app.join("node_modules/.bin/vite"))
            .arg("build")
            .current_dir(&app)
            .stdout(std::io::stderr()),
    )?;
    let site = root.path().join("static-site");
    copy(&app.join("dist"), &site.join("dist"))?;
    fs::copy(app.join("dui.json"), site.join("dui.json"))?;
    let [installed, development] = [installed, development].map(PathBuf::from);
    let (installed, development) = (installed.canonicalize()?, development.canonicalize()?);
    Ok(json!({
        "ok": true,
        "installed": follow(&installed, true, &app, [print, map, open])?,
        "development": follow(&development, false, &app, [print, map, open])?,
        "developmentStatic": follow(&development, false, &site, [print, built, open])?,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_come_from_marked_blocks() {
        let text = "<!-- quickstart:manifest -->\n```json\n{\"a\":1}\n```\n<!-- quickstart:first-run -->\n```sh\ndui --version\ndui map .\n```\n<!-- quickstart:static -->\n```sh\ndui map . --build-dir dist\n```\n";
        let found = recipe(text).expect("recipe");
        assert_eq!(found.manifest, json!({"a":1}));
        assert_eq!(found.first, [vec!["--version"], vec!["map", "."]]);
        assert_eq!(found.built, [["map", ".", "--build-dir", "dist"]]);
        for broken in [
            text.replace("dui map .\n", "npm start\n"),
            text.replace("quickstart:static", "static"),
            text.repeat(2),
            text.trim_end().trim_end_matches('`').to_owned(),
        ] {
            assert!(recipe(&broken).is_err(), "{broken}");
        }
    }
}
