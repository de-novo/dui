//! Load measurement: identity checks, peak readings and proof of a fresh, whole map.
use super::*;
use crate::{
    fixture::{snapshot, verify},
    load::{Options, Scale, address, agent, map_peak, measure},
    process::{self, End},
    watch::observe,
};
use std::os::unix::fs::symlink;

fn fixture() -> Result<Json> {
    data(
        r#"{"screens":[{"route":"/view-0.html","component":"view-0.html#document","name":"Records 0 run 17"}],
            "components":[{"id":"view-0.html#document","root":{"kind":"element","id":"root","tag":"html","children":[
              {"kind":"element","id":"row-0","tag":"li","props":{"data-key":{"kind":"literal","value":"0"}}},
              {"kind":"element","id":"row-1","tag":"li","props":{"data-key":{"kind":"literal","value":"1"}}}]}}]}"#,
    )
}

#[test]
fn an_intact_fixture_requires_a_fresh_title_and_its_actual_document() -> Result {
    let model = fixture()?;
    verify(&model, 1, 2, 17)?;
    fails(verify(&model, 1, 2, 18), "another run");
    fails(verify(&model, 2, 2, 17), "number of screens");
    let mut stale = model.clone();
    put(&mut stale, "screens.0.component", "view-1.html#document");
    fails(verify(&stale, 1, 2, 17), "another document");
    let mut duplicate = model.clone();
    push(&mut duplicate, "components", &model["components"][0]);
    fails(verify(&duplicate, 1, 2, 17), "Repeated component");
    Ok(())
}

#[test]
fn total_counts_cannot_hide_a_missing_duplicated_or_reordered_item() -> Result {
    let model = fixture()?;
    fails(verify(&model, 1, 3, 17), "number of list elements");
    let mut reordered = model.clone();
    let children = &model["components"][0]["root"]["children"];
    let reversed: Vec<Json> = children.items().iter().rev().cloned().collect();
    put(&mut reordered, "components.0.root.children", reversed);
    fails(verify(&reordered, 1, 2, 17), "out of order");
    let mut repeated = model.clone();
    put(&mut repeated, "components.0.root.children.1.id", "row-0");
    fails(verify(&repeated, 1, 2, 17), "Repeated list element");
    Ok(())
}

#[test]
fn the_runner_checks_binary_identity_and_repeat_bounds_before_launching() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let run = |hash: &str, repeats| {
        let scale = Scale {
            repeats,
            ..Scale::RELEASE
        };
        measure(&file, hash, scale, Options::default())
    };
    fails(run(&"0".repeat(64), 1), "CLI differs");
    for repeats in [0, 1001] {
        fails(run("", repeats), "between 1 and 1000");
    }
}

#[test]
fn map_peaks_have_platform_units_and_exactly_one_positive_reading() -> Result {
    let stats =
        " 0.15 real  0.11 user  0.01 sys\n  4096  maximum resident set size\n  0 page faults\n";
    assert_eq!(map_peak("macos", stats)?, 4096);
    assert_eq!(map_peak("linux", "4096\n")?, 4_194_304);
    for text in [
        "",
        "0",
        "-1",
        "1.25",
        "123 kB",
        "9999999999999999",
        "1\n2",
        stats,
    ] {
        fails(map_peak("linux", text), "map peak");
    }
    for text in [
        &stats.repeat(2),
        "  4096",
        "x 9 maximum resident set size",
        "0 maximum resident set size",
    ] {
        fails(map_peak("macos", text), "map peak");
    }
    fails(map_peak("other", "100"), "Unsupported RSS platform");
    Ok(())
}

#[test]
fn a_viewer_address_is_a_whole_loopback_origin() {
    let found = |line| address(line);
    assert_eq!(
        found("Viewer: http://127.0.0.1:4100/ (Ctrl+C)").as_deref(),
        Some("http://127.0.0.1:4100")
    );
    assert_eq!(found("http://127.0.0.1:/"), None);
    assert_eq!(found("http://192.0.2.1:4100/"), None);
}

#[test]
fn input_snapshots_detect_contents_and_replacements_without_following_links() -> Result {
    let folder = Folder::new()?;
    let root = folder.0.path();
    let file = folder.write("index.html", "alpha")?;
    let editable = snapshot(root, Some(&file))?;
    let before = snapshot(root, None)?;
    assert_eq!(snapshot(root, None)?, before);
    fs::write(&file, "bravo")?;
    let changed = snapshot(root, None)?;
    assert_ne!(changed, before);
    assert_eq!(snapshot(root, Some(&file))?, editable);
    fs::rename(folder.write("next", "bravo")?, &file)?;
    assert_ne!(snapshot(root, None)?, changed);
    assert_ne!(snapshot(root, Some(&file))?, editable);
    symlink(&file, folder.path("other"))?;
    fails(snapshot(root, None), "file type");
    Ok(())
}

#[test]
fn input_observation_catches_transient_files_and_restored_edits() -> Result {
    const EVENT: &str = "Unexpected filesystem event";
    let folder = Folder::new()?;
    let project = folder.path("app");
    let file = folder.write("app/src/Orders.tsx", "original")?;
    let transient = folder.path("app/src/transient");
    let backup = folder.path("app/src/Orders.tsx.bak");
    let write = |path: &Path, text: &str| -> Result { Ok(fs::write(path, text)?) };
    assert_eq!(observe(&project, None, || Ok(12))?, 12);
    let created = observe(&project, None, || {
        write(&transient, "temp")?;
        Ok(fs::remove_file(&transient)?)
    });
    fails(created, EVENT);
    let restored = observe(&project, None, || {
        write(&file, "changed")?;
        write(&file, "original")
    });
    fails(restored, EVENT);
    observe(&project, Some(&file), || write(&file, "intended"))?;
    fails(
        observe(&project, Some(&file), || Ok(())),
        "Missing intended",
    );
    let extra = observe(&project, Some(&file), || {
        write(&file, "intended")?;
        write(&backup, "unexpected")
    });
    fails(extra, EVENT);
    let failed = observe(&project, None, || -> Result { Err("Map failed".into()) });
    fails(failed, "Map failed");
    let left = fs::read_dir(folder.0.path())?.count();
    assert_eq!(left, 1, "The probes were not removed");
    Ok(())
}

/// Every step of a measurement against a real CLI, at a size a debug build can map.
#[test]
#[ignore = "set DUI_BIN to a built dui"]
fn a_real_cli_maps_reloads_and_reports_every_sample() -> Result {
    let binary = std::env::var_os("DUI_BIN").ok_or("Set DUI_BIN")?;
    let binary = absolute(Path::new(&binary))?;
    let hash = crate::files::hash_file(&binary)?;
    let options = Options {
        map_rss: Path::new("/usr/bin/time").exists(),
        observe_inputs: true,
    };
    let scale = Scale {
        repeats: 3,
        pages: 20,
        items: 500,
    };
    let result = measure(&binary, &hash, scale, options)?;
    let (benchmark, workload) = (&result["benchmark"], &result["workload"]);
    for (samples, count) in [
        (&benchmark["firstMapMs"], 2),
        (&benchmark["hundredScreensMs"], 1),
        (&benchmark["reloadMs"], 30),
        (&workload["thousandMs"], 1),
        (&workload["denseMs"], 1),
        (&workload["repeatedMs"], 3),
    ] {
        assert_eq!(samples.items().len(), count);
        assert!(
            samples
                .items()
                .iter()
                .all(|ms| ms.num().is_some_and(|ms| ms > 0.0))
        );
    }
    assert_eq!(benchmark["runs"].num(), Some(3.0));
    let peaks = if options.map_rss { 4.0 } else { 0.0 };
    assert_eq!(workload["checkedMaps"].num(), Some(8.0 + peaks));
    assert_eq!(workload["mapRssBytes"].entries().len() as f64, peaks);
    Ok(())
}

#[test]
fn the_local_viewer_is_never_read_through_a_proxy() -> Result {
    if is_child() {
        assert!(agent().config().proxy().is_none());
        return Ok(());
    }
    let test = "tests::load::the_local_viewer_is_never_read_through_a_proxy";
    child(test, |command| {
        command.env("HTTP_PROXY", "http://127.0.0.1:9");
        command.env("ALL_PROXY", "http://127.0.0.1:9");
    })
}

#[test]
fn a_stopped_child_can_clean_up_and_limits_stay_distinct() -> Result {
    let folder = Folder::new()?;
    let cleaned = folder.path("cleaned");
    let slow = folder.script(
        "slow",
        &format!(
            "trap 'echo done > \"{}\"; exit 0' TERM\necho ready\nwhile :; do sleep 0.05; done\n",
            cleaned.display()
        ),
    )?;
    let run = |script: &Path, limit| {
        let timeout = std::time::Duration::from_secs(2);
        process::run(&mut Command::new(script), timeout, limit)
    };
    assert!(matches!(run(&slow, 100)?.end, End::TimedOut));
    assert_eq!(fs::read_to_string(&cleaned)?, "done\n");
    let loud = folder.script("loud", "echo 12345\n")?;
    assert!(matches!(run(&loud, 5)?.end, End::TooLarge));
    let exact = run(&loud, 6)?;
    assert!(matches!(exact.end, End::Exited(status) if status.success()));
    assert_eq!(exact.stdout, b"12345\n");
    // Output that something else can still add to is not known to be whole.
    let held = folder.script("held", "sleep 4 &\necho 1\n")?;
    assert!(matches!(run(&held, 5)?.end, End::TimedOut));
    // A flood on stderr is too much output even while stdout stays open.
    let flood = folder.script(
        "flood",
        "trap '' PIPE\necho 1234567 >&2\nwhile :; do sleep 0.05; done\n",
    )?;
    assert!(matches!(run(&flood, 5)?.end, End::TooLarge));
    let started = std::time::Instant::now();
    let deaf = folder.script("deaf", "trap '' TERM\nwhile :; do sleep 0.05; done\n")?;
    assert!(matches!(run(&deaf, 5)?.end, End::TimedOut));
    let elapsed = started.elapsed().as_secs();
    assert!((5..60).contains(&elapsed), "{elapsed}");
    Ok(())
}

/// A release run watches more files than macOS lets a process open by default.
#[test]
fn input_observation_covers_more_files_than_the_usual_open_limit() -> Result {
    let folder = Folder::new()?;
    let project = folder.path("app");
    for page in 0..400 {
        folder.write(&format!("app/view-{page}.html"), "original")?;
    }
    for page in [0, 399] {
        let file = folder.path(&format!("app/view-{page}.html"));
        observe(&project, Some(&file), || Ok(fs::write(&file, "edited")?))?;
        let other = observe(&project, None, || Ok(fs::write(&file, "original")?));
        fails(other, "Unexpected filesystem event");
    }
    Ok(())
}
