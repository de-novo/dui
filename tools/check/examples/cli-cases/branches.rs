//! Compare captures of two Git branches (#66) and run the pull request check on them.
use super::{
    Case, Command, Env, Path, Result, Value, array, env, fs, hosts, json, output, path, string,
};

const IDENTITY: [(&str, &str); 4] = [
    ("GIT_AUTHOR_NAME", "dui-test"),
    ("GIT_AUTHOR_EMAIL", "dui-test@example.com"),
    ("GIT_COMMITTER_NAME", "dui-test"),
    ("GIT_COMMITTER_EMAIL", "dui-test@example.com"),
];

fn git(dir: &Path, args: &[&str]) -> Result<String> {
    let mut command = Command::new("git");
    command.current_dir(dir).args(args).envs(IDENTITY);
    Ok(output(&mut command)?.trim().to_owned())
}

pub(super) fn check(c: &Case) -> Result<Value> {
    let mut summary = heading(c)?;
    summary["regressions"] = regressions(c)?;
    Ok(summary)
}

/// A heading edit on a branch names its file, text and pixels, equally over CLI and MCP.
fn heading(c: &Case) -> Result<Value> {
    c.toggle()?;
    let site = path(&c.site);
    let manifest = c.manifest(json!({
        "tsconfig": "tsconfig.json",
        "path": "/",
        "widths": [375],
        "readySelector": "[data-testid=catalog]",
    }))?;
    fs::write(c.site.join(".gitignore"), "node_modules/\ndist/\n")?;
    git(&c.site, &["init", "-b", "main"])?;
    git(&c.site, &["add", "."])?;
    git(&c.site, &["commit", "-m", "init main"])?;
    let none: Env = &[];
    let capture = |args: &[&str]| -> Result<Value> {
        let report = c.execute(none, args)?.json()?;
        assert!(!string(&report["output"]).is_empty(), "{report}");
        Ok(report)
    };
    capture(&["run", site, path(&manifest)])?;

    git(&c.site, &["checkout", "-b", "feat/ui-update"])?;
    let source = c.site.join("main.tsx");
    let edited = fs::read_to_string(&source)?.replacen(
        "<h1>Catalog</h1>",
        "<h1>Updated Branch Catalog</h1>",
        1,
    );
    fs::write(&source, edited)?;
    git(&c.site, &["add", "main.tsx"])?;
    git(&c.site, &["commit", "-m", "feat: update heading"])?;
    let feature = capture(&["run", site, path(&manifest), "--changed-since", "main"])?;
    let since = &feature["changedSince"];
    assert_eq!(since["baseRef"], "main");
    for key in ["gitChangedFiles", "affectedFiles"] {
        assert!(array(&since[key]).contains(&json!("main.tsx")), "{since}");
    }

    let diff = c.run(&["diff", "--base", "main", "--project", site])?;
    let served = hosts::mcp(c, "diff", json!({"baseBranch":"main","project":site}))?;
    assert_eq!(diff, served);
    assert_eq!(diff["beforeBranch"], "main");
    assert_eq!(diff["afterBranch"], "feat/ui-update");
    let changed = &diff["summary"]["changed"];
    assert!(changed.as_u64() >= Some(1), "{diff}");
    let cell = &diff["screens"][0]["cells"][0];
    assert!(
        array(&cell["changedFiles"]).contains(&json!("main.tsx")),
        "{cell}"
    );
    let pixels = &cell["pixelDiff"]["diffPixels"];
    assert!(pixels.as_u64() > Some(0), "{cell}");
    let render = &cell["renderDiff"];
    assert!(render["textChanged"].as_u64() >= Some(1), "{render}");
    let title = array(&render["changes"])
        .iter()
        .find(|change| {
            change["kind"] == "text-changed"
                && change["tag"] == "h1"
                && change["beforeText"] == "Catalog"
                && change["afterText"] == "Updated Branch Catalog"
        })
        .ok_or_else(|| format!("missing heading change: {render}"))?;
    for size in ["width", "height"] {
        assert!(title["afterRect"][size].as_f64() > Some(0.0), "{title}");
    }
    let visual = c.run(&[
        "diff",
        "--base",
        "main",
        "--project",
        site,
        "--regressions-only",
    ])?;
    assert_eq!(visual["verification"]["regressedCells"], 0);
    Ok(json!({
        "ok": true,
        "beforeBranch": diff["beforeBranch"],
        "afterBranch": diff["afterBranch"],
        "changedCells": changed,
        "diffPixels": pixels,
        "renderDiffSummary": title["summary"],
        "changedSince": since,
        "cliMcpParity": true,
    }))
}

const SCREEN: &str = include_str!("branches/index.html");

/// Two commits render identical documents. The changed screen assertion fails only on the
/// narrow Korean screen, and another route has been unverified since the base commit.
fn regressions(c: &Case) -> Result<Value> {
    let site = c.dir.path().join("screen-app");
    fs::create_dir(&site)?;
    let html = SCREEN.trim_end();
    for name in ["index.html", "existing.html"] {
        fs::write(site.join(name), html)?;
    }
    let spec = json!({
        "host": "static",
        "path": "/",
        "widths": [375, 1280],
        "locales": ["en", "ko"],
        "readySelector": "#ready",
        "scenarios": [{"path":"/existing.html","readySelector":"#never"}],
    });
    let config = site.join("dui.json");
    fs::write(&config, spec.to_string())?;
    git(&site, &["init", "-b", "main"])?;
    git(&site, &["add", "."])?;
    git(&site, &["commit", "-m", "baseline screen assertions"])?;
    let base = c.run(&["run", path(&site), path(&config)])?;
    git(&site, &["checkout", "-b", "feat/screen-regression"])?;
    let mut changed = spec.clone();
    changed["readySelector"] = json!("#wide");
    fs::write(&config, changed.to_string())?;
    git(&site, &["commit", "-am", "change screen assertion"])?;
    let head = c.run(&["run", path(&site), path(&config), "--force"])?;
    let captured = string(&head["output"]);
    c.invoke(
        "home",
        &["recheck", captured, path(&site), path(&config)],
        5,
    )?;

    let full = ["diff", "--base", "main", "--project", path(&site)];
    let mut only = full.to_vec();
    only.push("--regressions-only");
    let gate = c.invoke("home", &only, 5)?;
    assert_eq!(gate["after"]["path"], head["output"]);
    assert_eq!(gate["before"]["path"], base["output"]);
    assert!(gate.get("screens").is_none());
    let verdict = &gate["verification"];
    for (key, value) in [
        ("matchedCells", 8),
        ("comparedChecks", 16),
        ("regressedCells", 1),
    ] {
        assert_eq!(verdict[key], value, "{key}");
    }
    let [row] = array(&verdict["regressions"]) else {
        return Err(format!("expected one regression: {verdict}").into());
    };
    let [failed] = array(&row["checks"]) else {
        return Err(format!("expected one failed check: {row}").into());
    };
    assert_eq!(
        json!([row["path"], row["width"], row["locale"], failed["check"]]),
        json!(["/", 375, "ko", "screen"])
    );
    assert_eq!(failed["evidence"]["selectorVisible"], false);
    let image = |report: &Value| {
        array(&report["cells"])
            .iter()
            .find(|cell| cell["state"] == row["state"] && cell["width"] == row["width"])
            .and_then(|cell| cell["image"].as_str().map(str::to_owned))
    };
    assert!(image(&base).is_some());
    assert_eq!(image(&base), image(&head));

    let branch = c.run(&full)?;
    assert_eq!(branch["verification"], *verdict);
    assert_eq!(branch["summary"]["changed"], 1);
    assert_eq!(
        branch["screens"][0]["cells"][0]["after"]["screenStatus"],
        "unverified"
    );
    let empty = c.dir.path().join("empty-capture");
    fs::create_dir(&empty)?;
    fs::write(empty.join("report.json"), json!({"cells":[]}).to_string())?;
    let incomparable = c.invoke(
        "home",
        &[
            "diff",
            string(&base["output"]),
            path(&empty),
            "--regressions-only",
        ],
        2,
    )?;
    let unknown = &incomparable["verification"];
    assert_eq!(unknown["verdict"], "inconclusive");
    assert_eq!(unknown["unmatchedBaseCells"], 8);
    let served = hosts::mcp(
        c,
        "diff",
        json!({"baseBranch":"main","project":path(&site),"regressionsOnly":true}),
    )?;
    assert_eq!(served, gate);
    only.push("--markdown");
    let markdown = c.expect(&[], &only, 5)?.stdout;
    for part in ["verified → unverified", "375px", "#wide", "visible false"] {
        assert!(markdown.contains(part), "missing {part}: {markdown}");
    }
    assert!(!markdown.contains("existing.html"), "{markdown}");
    pull_request(c, &site, &spec)?;
    Ok(json!({
        "regressedCells": verdict["regressedCells"],
        "matchedCells": verdict["matchedCells"],
        "comparedChecks": verdict["comparedChecks"],
        "identicalImages": true,
        "cliMcpParity": true,
        "gateExit": 5,
    }))
}

/// Run the pull request check on separate exact checkouts. A repair clears it even though the
/// unrelated route still lacks evidence.
fn pull_request(c: &Case, site: &Path, spec: &Value) -> Result {
    let checkout = c.dir.path().join("pinned-base");
    git(
        c.dir.path(),
        &[
            "clone",
            "--quiet",
            "--branch",
            "main",
            "--single-branch",
            path(site),
            path(&checkout),
        ],
    )?;
    let base = git(&checkout, &["rev-parse", "HEAD"])?;
    let check = |head: &str, code: i32| -> Result<String> {
        let summary = c.dir.path().join("job-summary.md");
        fs::write(&summary, "")?;
        let run = Command::new("cargo")
            .args(["run", "--quiet", "--locked", "-p", "dui-check"])
            .args(["--example", "pr-captures", "--"])
            .args([&c.binary, &checkout])
            .arg(site)
            .args([&base, head])
            .current_dir(env::current_dir()?)
            .env("GITHUB_STEP_SUMMARY", &summary)
            .output()?;
        ensure!(
            run.status.code() == Some(code),
            "expected {code}, got {}: {}{}",
            run.status,
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
        Ok(fs::read_to_string(&summary)?)
    };
    let broken = git(site, &["rev-parse", "HEAD"])?;
    let summary = check(&broken, 5)?;
    assert!(
        summary.starts_with("# New verification regressions"),
        "{summary}"
    );
    for part in [&base, &broken, "375px | ko | screen"] {
        assert!(summary.contains(part), "missing {part}: {summary}");
    }
    assert!(!summary.contains("existing.html"), "{summary}");

    let html = SCREEN.trim_end();
    fs::write(
        site.join("index.html"),
        html.replacen("display:none", "display:block", 1),
    )?;
    let added = site.join("new-web-app");
    fs::create_dir(&added)?;
    fs::write(added.join("index.html"), html)?;
    fs::write(added.join("dui.json"), spec.to_string())?;
    git(site, &["add", "."])?;
    git(
        site,
        &[
            "commit",
            "-m",
            "repair mobile Korean screen and add a web app",
        ],
    )?;
    let summary = check(&git(site, &["rev-parse", "HEAD"])?, 0)?;
    assert!(
        summary.starts_with("# No new verification regressions"),
        "{summary}"
    );
    for part in [
        "16 compared checks",
        "new-web-app</code> — present only on the head commit",
    ] {
        assert!(summary.contains(part), "missing {part}: {summary}");
    }
    let summary = check(&broken, 2)?;
    assert!(
        summary.starts_with("# Inconclusive") && summary.contains("does not match"),
        "{summary}"
    );
    Ok(())
}
