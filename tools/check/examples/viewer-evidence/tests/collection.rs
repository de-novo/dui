//! Whole collections over a temporary archive: scope, order, reuse and input changes.
use super::*;
use crate::{
    collect::{Execute, Options, collect, tools},
    files::{digest, hash_file, input_evidence, is_digest},
    readiness::{collect_planned, evaluate},
    replay::Request,
};
use std::{
    collections::BTreeSet,
    os::unix::fs::symlink,
    sync::{
        Barrier, Mutex, PoisonError,
        atomic::{AtomicUsize, Ordering::SeqCst},
    },
};

const MISMATCH: &str = "Site prefix requires the mapped application root: sample";

fn unused(_: &Request) -> Result<Json> {
    Err("A plan never runs a case".into())
}

fn failed(request: &Request) -> Json {
    obj! {
        "job" => request.job.json(),
        "elapsedMs" => 0.0,
        "status" => "failed",
        "details" => Json::Null,
    }
}

/// A complete replay of the requested case from this build.
fn executed(request: &Request, build: &Path) -> Result<Json> {
    let mut details = details()?;
    put(
        &mut details,
        "input.root",
        build.to_string_lossy().into_owned(),
    );
    put(&mut details, "input.width", request.job.width);
    put(&mut details, "input.height", request.job.height);
    if let Some(prefix) = request.environment.asset_prefix {
        put(&mut details, "input.assetPrefix", prefix);
    }
    let mut raw = raw(&item()?, details);
    raw.set("job", request.job.json());
    raw.set("elapsedMs", 7.0);
    Ok(raw)
}

fn spec(app: &Json) -> Json {
    obj! { "apps" => vec![app.clone()] }
}

/// A mapped application with one screen and its build.
fn archive() -> Result<Folder> {
    let folder = Folder::new()?;
    folder.write("browserless-next/index.html", "build")?;
    folder.write("bin", "1")?;
    folder.put(
        "map.json",
        &obj! { "output" => folder.path("").to_string_lossy().into_owned(), "cells" => cells()? },
    )?;
    folder.put("source-model.json", &model(&[page()?]))?;
    folder.put("spec.json", &spec(&app()))?;
    Ok(folder)
}

fn run(folder: &Folder, options: Options, execute: Execute) -> Result<Json> {
    let binary = folder.path("bin");
    let options = Options {
        binary: options.binary.or(Some(&binary)),
        ..options
    };
    collect(&folder.path("spec.json"), options, execute)
}

fn total(report: &Json, field: &str) -> Option<f64> {
    report["summary"]["projects"][0][field].num()
}

#[test]
fn misspelled_expectations_fail_before_any_replay() -> Result {
    let folder = archive()?;
    for bad in [
        r#"{"headings":"Title"}"#,
        r#"{"headings":[]}"#,
        r#"{"headings":["A","  "]}"#,
        r#"{"headings":["A",4]}"#,
        r#"{"heading":"A","headings":["A"]}"#,
        r#"{"controls":[]}"#,
        r#"{"controlsByViewport":{}}"#,
        r#"{"controlsByViewport":{"390x884":["button"]}}"#,
        r#"{"controlsByViewport":{"390x844":[]}}"#,
        r#"{"controlsByViewport":{"390x844":"input"}}"#,
        r#"{"controlsByViewport":{"390x844":[" "]}}"#,
        r#"{"controlsByViewport":{"390x844":[23]}}"#,
        r#"{"links":"/start"}"#,
        r#"{"locale":" "}"#,
    ] {
        let mut app = app();
        app.set("expect", obj! { "/start" => data(bad)? });
        folder.put("spec.json", &spec(&app))?;
        fails(
            run(&folder, Options::default(), &unused),
            "Invalid viewer expectation",
        );
    }
    Ok(())
}

#[test]
fn a_focused_replay_keeps_the_other_view_untested_and_preserves_the_archive() -> Result {
    let folder = archive()?;
    let build = folder.path("browserless-next");
    folder.put(
        "source-model.json",
        &obj! {
            "screens" => vec![page()?, with(&page()?, r#"{"id":"b","route":"/other"}"#)?],
            "components" => data(
                r#"[{"id":"root","root":{"kind":"instance","component":"child"},"slots":[{"kind":"local","id":"toggle"}]}]"#,
            )?,
        },
    )?;
    let mut app = app();
    app.set("build", digest(&build)?);
    let mut selected = spec(&app);
    selected.set("viewports", data("[[390,844]]")?);
    folder.put("spec.json", &selected)?;
    let before = digest(folder.0.path())?;
    let calls = AtomicUsize::new(0);
    let options = Options {
        route: Some(ROUTE),
        ..Options::default()
    };
    let result = run(&folder, options, &|request| {
        calls.fetch_add(1, SeqCst);
        assert_eq!(request.job.locale, "ko");
        assert!(!fs::read(request.model)?.is_empty());
        executed(request, &build)
    })?;
    assert_eq!(calls.into_inner(), 1);
    assert_eq!(result["summary"]["counts"]["untested"].num(), Some(1.0));
    same(
        &result["projects"][0]["inventory"][0]["instances"],
        r#"["child"]"#,
    )?;
    assert_eq!(digest(folder.0.path())?, before);
    folder.write("browserless-next/index.html", "changed")?;
    fails(run(&folder, Options::default(), &unused), "digest mismatch");
    fs::remove_dir_all(&build)?;
    fails(run(&folder, Options::default(), &unused), "digest mismatch");
    Ok(())
}

#[test]
fn a_mounted_site_must_run_in_the_mapped_application_directory() -> Result {
    let folder = archive()?;
    let place = |path: &str| folder.path(path).to_string_lossy().into_owned();
    let site = with(&app(), r#"{"root":"project/site","sitePrefix":"/manual/"}"#)?;
    let project = obj! { "projectRoot" => place("project"), "app" => "site" };
    folder.write("project/site/index.html", "same bytes")?;
    folder.write("copy/index.html", "same bytes")?;
    folder.put("spec.json", &spec(&site))?;
    let calls = AtomicUsize::new(0);
    let moves = |request: &Request| {
        calls.fetch_add(1, SeqCst);
        folder.put("snapshot.json", &obj! { "projectRoot" => place("copy") })?;
        executed(request, Path::new("build"))
    };
    let planned = || {
        let options = Options {
            plan_only: true,
            ..Options::default()
        };
        run(&folder, options, &unused)
    };
    assert_eq!(error(planned()), MISMATCH);
    symlink(folder.path("copy"), folder.path("project/alias"))?;
    let copied = with(&site, r#"{"root":"copy"}"#)?;
    folder.put("spec.json", &spec(&copied))?;
    for app in [
        r#""../copy""#,
        r#""alias""#,
        "42",
        r#""/site""#,
        r#""site\\child""#,
    ] {
        let snapshot = with(&project, &format!(r#"{{"app":{app}}}"#))?;
        folder.put("snapshot.json", &snapshot)?;
        assert_eq!(
            error(run(&folder, Options::default(), &moves)),
            MISMATCH,
            "{app}"
        );
    }
    folder.put("snapshot.json", &project)?;
    assert_eq!(error(planned()), MISMATCH);
    assert_eq!(error(run(&folder, Options::default(), &moves)), MISMATCH);
    assert_eq!(calls.load(SeqCst), 0);
    let served = with(&app(), r#"{"root":"copy","assetPrefix":"/assets/"}"#)?;
    folder.put("spec.json", &spec(&served))?;
    planned()?;
    folder.put("spec.json", &spec(&site))?;
    folder.put("snapshot.json", &with(&project, r#"{"app":"site/"}"#)?)?;
    let report = planned()?;
    assert_eq!(report["rows"].items().len(), 2);
    assert!(!report.text().contains(&place("")));
    folder.put(
        "snapshot.json",
        &obj! { "projectRoot" => place("project/site"), "app" => "." },
    )?;
    planned()?;
    assert_eq!(error(run(&folder, Options::default(), &moves)), MISMATCH);
    assert!(calls.into_inner() > 0);
    Ok(())
}

/// The archive of the reuse tests, with every kind of input a replay reads.
fn inputs() -> Result<(Folder, Json)> {
    let folder = archive()?;
    folder.write("asset-a.ttf", "font")?;
    folder.write("snapshot.json", "{}")?;
    folder.write("photo.bin", "image")?;
    folder.write(
        "inputs.json",
        r#"{"privateValue":"never serialize","assets":{"photo":{"file":"photo.bin"}}}"#,
    )?;
    let app = with(
        &app(),
        r#"{"inputs":"inputs.json","origin":"https://dui.local","expect":{"/ko/start":{"heading":"시작"}}}"#,
    )?;
    folder.put("spec.json", &spec(&app))?;
    Ok((folder, app))
}

#[test]
fn bounded_workers_retain_plan_order_and_plans_never_run() -> Result {
    let (folder, _) = inputs()?;
    let build = folder.path("browserless-next");
    let plan_only = Options {
        plan_only: true,
        ..Options::default()
    };
    let planned = run(&folder, plan_only, &unused)?;
    assert!(!planned["rows"].items().is_empty());
    for row in planned["rows"].items() {
        assert!(row["execution"].is("untested") && row["evidenceKey"].is_none());
    }
    // Neither case ends before both have started, so this needs two workers. The first
    // case then ends last.
    let (both, second) = (Barrier::new(2), Barrier::new(2));
    let binding = folder.path("inputs.json").canonicalize()?;
    let jobs = |jobs| Options {
        jobs: Some(jobs),
        ..Options::default()
    };
    let first = run(&folder, jobs(2), &|request| {
        assert_eq!(request.model, folder.path("source-model.json"));
        assert_eq!(request.environment.inputs, Some(binding.as_path()));
        assert_eq!(request.environment.origin, Some("https://dui.local"));
        both.wait();
        if request.job.width == 390 {
            second.wait();
        }
        let result = executed(request, &build);
        if request.job.width != 390 {
            second.wait();
        }
        result
    })?;
    assert!(planned["projects"] == first["projects"]);
    assert!(planned["binaryHash"] == first["binaryHash"]);
    let widths: Vec<_> = first["rows"]
        .items()
        .iter()
        .map(|row| row["width"].num())
        .collect();
    assert_eq!(widths, [Some(390.0), Some(1440.0)]);
    assert_eq!(total(&first, "matchedScreenChecks"), Some(2.0));
    assert!(!first.text().contains("never serialize"));
    fails(run(&folder, jobs(4), &unused), "jobs");
    Ok(())
}

#[test]
fn reuse_needs_an_intact_row_of_the_same_inputs_and_application() -> Result {
    let (folder, app) = inputs()?;
    let build = folder.path("browserless-next");
    let previous = folder.path("previous.json");
    let calls = AtomicUsize::new(0);
    let execute = |request: &Request| {
        calls.fetch_add(1, SeqCst);
        executed(request, &build)
    };
    let again = |app: Option<&'static str>| {
        let options = Options {
            app,
            reuse: Some(&previous),
            ..Options::default()
        };
        run(&folder, options, &execute)
    };
    let first = run(&folder, Options::default(), &execute)?;
    folder.put("previous.json", &first)?;
    let second = again(None)?;
    assert_eq!(calls.load(SeqCst), 2);
    assert_eq!(total(&second, "reused"), Some(2.0));
    assert_eq!(second["summary"]["freshElapsedMs"].num(), Some(0.0));

    let mut edited = first.clone();
    put(&mut edited, "rows.0.textNodes", 123.0);
    folder.put("previous.json", &edited)?;
    assert_eq!(total(&again(None)?, "reused"), Some(1.0));

    folder.put("previous.json", &second)?;
    let other = with(&app, r#"{"id":"another"}"#)?;
    folder.put("spec.json", &obj! { "apps" => vec![app.clone(), other] })?;
    let focused = again(Some("another"))?;
    assert_eq!(total(&focused, "untested"), Some(2.0));
    assert_eq!(total(&focused, "reused"), Some(0.0));

    let expected = with(&app, r#"{"expect":{"/ko/start":{"heading":"New"}}}"#)?;
    folder.put("spec.json", &spec(&expected))?;
    assert_eq!(total(&again(None)?, "reused"), Some(0.0));
    folder.put("spec.json", &spec(&app))?;
    for name in [
        "bin",
        "asset-a.ttf",
        "inputs.json",
        "photo.bin",
        "browserless-next/index.html",
        "snapshot.json",
        "source-model.json",
    ] {
        let before = fs::read(folder.path(name))?;
        folder.write(name, [&before[..], b" "].concat())?;
        assert_eq!(total(&again(None)?, "reused"), Some(0.0), "{name}");
        folder.write(name, before)?;
    }
    assert_eq!(total(&again(None)?, "reused"), Some(2.0));

    let prefixed = with(&app, r#"{"assetPrefix":"/site/v1/"}"#)?;
    folder.put("spec.json", &spec(&prefixed))?;
    let options = Options {
        reuse: Some(&previous),
        ..Options::default()
    };
    let mismatch = run(&folder, options, &|request| {
        let mut row = executed(request, &build)?;
        put(&mut row, "details.input.assetPrefix", Json::Undef);
        Ok(row)
    })?;
    assert_eq!(total(&mismatch, "reused"), Some(0.0));
    for row in mismatch["rows"].items() {
        assert!(row["reason"].is("asset-prefix-mismatch"));
    }
    let mounted = again(None)?;
    assert_eq!(total(&mounted, "matchedScreenChecks"), Some(2.0));
    assert!(is_digest(&mounted["projects"][0]["assetPrefixHash"]));
    assert!(!mounted.text().contains("/site/v1/"));
    for (change, expected) in [
        (r#"{"assetPrefix":"/site/../"}"#, "asset prefix"),
        (r#"{"origin":"https://user:pass@dui.local"}"#, "origin"),
    ] {
        folder.put("spec.json", &spec(&with(&app, change)?))?;
        fails(run(&folder, Options::default(), &execute), expected);
    }
    Ok(())
}

#[test]
fn a_stylesheet_cache_binds_reuse_and_cannot_change_during_a_replay() -> Result {
    let (folder, app) = inputs()?;
    let build = folder.path("browserless-next");
    let previous = folder.path("previous.json");
    let options = Options {
        reuse: Some(&previous),
        ..Options::default()
    };
    let execute = |request: &Request| executed(request, &build);
    folder.put(
        "previous.json",
        &run(&folder, Options::default(), &execute)?,
    )?;
    let (cache, sheet) = super::cache::stylesheet(&folder)?;
    folder.put(
        "spec.json",
        &spec(&with(&app, r#"{"stylesheetCache":"private-sheets"}"#)?),
    )?;
    let pinned = run(&folder, options, &execute)?;
    let project = &pinned["projects"][0];
    assert_eq!(project["inputEvidenceVersion"].num(), Some(2.0));
    assert!(project["stylesheetCacheHash"].is(&digest(&cache)?));
    for private in ["private-sheets", "private-selector", "styles.invalid"] {
        assert!(!pinned.text().contains(private));
    }
    assert_eq!(total(&pinned, "reused"), Some(0.0));
    folder.put("previous.json", &pinned)?;
    assert_eq!(
        total(&run(&folder, options, &execute)?, "reused"),
        Some(2.0)
    );
    let fetched = with(&sheet.metadata, r#"{"fetchedAt":"2026-12-01T00:00:00Z"}"#)?;
    fs::write(&sheet.entry, fetched.text())?;
    assert_eq!(
        total(&run(&folder, options, &execute)?, "reused"),
        Some(0.0)
    );
    let changed = run(&folder, Options::default(), &|request| {
        fs::write(&sheet.entry, sheet.metadata.text())?;
        executed(request, &build)
    });
    fails(changed, "Replay inputs changed");
    Ok(())
}

#[test]
fn published_input_digests_follow_automatic_selection_and_explicit_precedence() -> Result {
    let folder = archive()?;
    let collected = || {
        let seen = Mutex::new(BTreeSet::new());
        let report = run(&folder, Options::default(), &|request| {
            let inputs = request.environment.inputs.map(Path::to_path_buf);
            seen.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(inputs);
            Ok(failed(request))
        })?;
        let seen = seen.into_inner().unwrap_or_else(PoisonError::into_inner);
        Ok::<_, crate::Error>((report["projects"][0].clone(), seen, report.text()))
    };
    let (absent, seen, _) = collected()?;
    assert!(absent["inputsHash"].is_null());
    assert_eq!(seen, BTreeSet::from([None]));

    folder.write("private-photo.bin", "private-content")?;
    let sibling = folder.write(
        "source-inputs.json",
        r#"{"assets":{"photo":{"file":"private-photo.bin"},"inline":{"value":"not a file","file":"absent"}}}"#,
    )?;
    let (implicit, seen, text) = collected()?;
    assert_eq!(seen, BTreeSet::from([Some(sibling.clone())]));
    assert_eq!(implicit["inputEvidenceVersion"].num(), Some(1.0));
    let before = input_evidence(Some(&sibling))?;
    assert!(is_digest(&before.0) && is_digest(&before.1));
    assert!(implicit["inputsHash"] == before.0 && implicit["inputAssetsHash"] == before.1);
    assert!(!text.contains("private-photo") && !text.contains("private-content"));

    folder.write("private-photo.bin", "replaced")?;
    let (changed, _, _) = collected()?;
    assert!(changed["inputsHash"] == before.0);
    assert!(changed["inputAssetsHash"] != before.1);
    let during = run(&folder, Options::default(), &|request| {
        folder.write("private-photo.bin", "during replay")?;
        Ok(failed(request))
    });
    fails(during, "inputs changed");

    let chosen = folder
        .write("override.json", r#"{"assets":{}}"#)?
        .canonicalize()?;
    folder.put(
        "spec.json",
        &spec(&with(&app(), r#"{"inputs":"override.json"}"#)?),
    )?;
    let (explicit, seen, _) = collected()?;
    assert_eq!(seen, BTreeSet::from([Some(chosen.clone())]));
    assert!(explicit["inputsHash"] == input_evidence(Some(&chosen))?.0);
    assert!(explicit["inputAssetsHash"].is_null());

    folder.put("spec.json", &spec(&app()))?;
    fs::remove_file(sibling)?;
    let appeared = run(&folder, Options::default(), &|request| {
        folder.write("source-inputs.json", "{}")?;
        Ok(failed(request))
    });
    fails(appeared, "inputs changed");
    Ok(())
}

#[test]
fn planned_collection_prunes_extra_work_without_erasing_discovery() -> Result {
    let folder = archive()?;
    let revision = "b".repeat(40);
    let mut map = crate::files::read(&folder.path("map.json"))?;
    map.set("snapshot", obj! { "commit" => revision.as_str() });
    folder.put("map.json", &map)?;
    let extra = with(&page()?, r#"{"id":"other","route":"/extra"}"#)?;
    let source = folder.put("source-model.json", &model(&[page()?, extra]))?;
    let mut selected = spec(&with(
        &app(),
        r#"{"times":[0,100],"expect":{"/absent":{"source":"src/missing"}}}"#,
    )?);
    selected.set("viewports", data("[[390,844],[768,1024],[1440,920]]")?);
    let specs = [folder.put("spec.json", &selected)?];
    let binary = folder.path("bin");
    let inventory = obj! {
        "version" => 1.0,
        "binaryHash" => hash_file(&binary)?,
        "projects" => vec![obj! {
            "app" => "sample",
            "repository" => "test/sample",
            "revision" => revision,
            "build" => digest(&folder.path("browserless-next"))?,
            "modelHash" => hash_file(&source)?,
            "screens" => data(
                r#"[{"id":"first","route":"/ko/start","locale":"ko","times":[0]},
                    {"id":"missing","route":"/absent","locale":"en"}]"#,
            )?,
        }],
    };
    let seen = Mutex::new(BTreeSet::new());
    let planned = |inventory: &Json, jobs| {
        let options = Options {
            jobs: Some(jobs),
            binary: Some(&binary),
            ..Options::default()
        };
        collect_planned(inventory, &specs, options, &|request| {
            let job = request.job;
            let case = (
                job.route.clone(),
                job.locale.clone(),
                job.width,
                job.state(),
            );
            let fresh = seen
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(case);
            assert!(fresh, "A case ran twice");
            Ok(failed(request))
        })
    };
    let report = planned(&inventory, 2)?;
    let mut expected = BTreeSet::new();
    for width in [390, 768, 1440] {
        for state in ["combined", "time:0"] {
            expected.insert((ROUTE.into(), "ko".into(), width, state.into()));
        }
    }
    assert_eq!(
        std::mem::take(&mut *seen.lock().unwrap_or_else(PoisonError::into_inner)),
        expected
    );
    assert_eq!(report["projects"][0]["inventory"].items().len(), 2);
    let count = |route: &str, execution: &str| {
        let rows = report["rows"].items().iter();
        rows.filter(|row| row["route"].is(route) && row["execution"].is(execution))
            .count()
    };
    assert_eq!(count("/extra", "untested"), 9);
    assert_eq!(count("/absent", "blocked"), 9);
    let assessment = evaluate(&inventory, std::slice::from_ref(&report), None)?;
    let cases = assessment["cases"].items();
    assert_eq!(cases.len(), 9);
    assert_eq!(
        cases
            .iter()
            .filter(|case| case["route"].is("/absent"))
            .count(),
        3
    );
    assert_eq!(assessment["ready"].bool(), Some(false));
    for (path, value) in [
        ("binaryHash", Json::from("a".repeat(64))),
        ("projects.0.screens.0.times", vec![99.0].into()),
        ("projects.0.modelHash", "c".repeat(64).into()),
    ] {
        let mut changed = inventory.clone();
        put(&mut changed, path, value);
        fails(planned(&changed, 1), "preflight");
    }
    assert!(
        seen.into_inner()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty()
    );
    Ok(())
}

#[test]
fn a_changed_tool_has_another_identity() -> Result {
    let folder = Folder::new()?;
    let paths = [
        folder.write("dui", "a")?,
        folder.write("node", "b")?,
        folder.write("check", "c")?,
    ];
    let files: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
    let before = tools(&files);
    assert!(before.is_some());
    for file in &files {
        let kept = fs::read(file)?;
        fs::write(file, "changed")?;
        assert_ne!(tools(&files), before);
        fs::write(file, kept)?;
    }
    assert_eq!(tools(&files), before);
    fs::remove_file(files[1])?;
    assert_eq!(tools(&files), None);
    Ok(())
}

#[test]
fn a_model_without_screens_or_components_is_an_error() -> Result {
    let folder = archive()?;
    for field in ["screens", "components"] {
        let mut model = model(&[page()?]);
        model.set(field, Json::Undef);
        folder.put("source-model.json", &model)?;
        fails(
            run(&folder, Options::default(), &unused),
            "Expected screens and components",
        );
    }
    Ok(())
}

#[test]
fn a_deeply_nested_page_is_collected() -> Result {
    deep(|| {
        let folder = archive()?;
        let build = folder.path("browserless-next");
        let result = run(&folder, Options::default(), &|request| {
            let mut row = executed(request, &build)?;
            let mut tree = obj! { "kind" => "text", "value" => "deep" };
            for _ in 0..3000 {
                tree = obj! { "kind" => "element", "tag" => "div", "children" => vec![tree] };
            }
            let mut root = row["details"]["tree"].clone();
            push(&mut root, "children", tree);
            put(&mut row, "details.tree", root);
            Ok(row)
        })?;
        for row in result["rows"].items() {
            assert!(
                row["execution"].is("executed"),
                "{}",
                row["execution"].text()
            );
        }
        Ok(())
    })
}
