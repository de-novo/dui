//! Capture Android screens through a stand-in for `adb`, then map projects without a device.
use super::{
    Case, Path, Result, Value, array, env, find, fs, hosts, json, mobile, path, read, string,
};

const MISSING: (&str, &str) = ("DUI_ADB", "/nonexistent/adb");
const MANIFEST: &str = "src/main/AndroidManifest.xml";

struct Fixture {
    project: &'static str,
    activity: &'static str,
    name: &'static str,
    class: &'static str,
    widths: &'static [u32],
}
const FIXTURES: [Fixture; 2] = [
    Fixture {
        project: "fixtures/android-compose",
        activity: "sh.dui.fixture/.SettingsActivity",
        name: ".SettingsActivity",
        class: "sh.dui.fixture.SettingsActivity",
        widths: &[720, 1080],
    },
    Fixture {
        project: "fixtures/source-preview-native/android",
        activity: "sh.dui.sourcepreview/.HostActivity",
        name: ".HostActivity",
        class: "sh.dui.sourcepreview.HostActivity",
        widths: &[1080],
    },
];

pub(super) fn check(c: &Case) -> Result<Value> {
    let adb = hosts::install(c, "mock-adb")?;
    let app = mobile::Mobile {
        manifest: json!({
            "host": "android",
            "package": "com.example.shop",
            "path": "/home",
            "deepLink": "app://home",
            "widths": [1080],
            "settleMs": 0,
            "scenarios": [{"path":"/checkout","deepLink":"app://checkout"}],
        }),
        source: "MainScreen.kt",
        before: "const val PAY_LABEL = \"Pay $29\"\n",
        after: "const val PAY_LABEL = \"Pay $39\"\n",
        env: &[("DUI_ADB", path(&adb))],
        missing: &[MISSING],
        surface: "android-mobile",
        reason: "no-android-emulator",
    };
    let (mut summary, checkout) = mobile::check(c, &app)?;
    assert_eq!(
        checkout["observation"]["android"]["serial"],
        "emulator-5554"
    );

    let spy = hosts::install(c, "mock-spy")?;
    let log = c.dir.path().join("spy.log");
    let plans = FIXTURES
        .iter()
        .map(|fixture| plan(c, fixture, &spy, &log))
        .collect::<Result<Vec<_>>>()?;
    without_manifest(c, &spy)?;
    assert!(!log.try_exists()?, "zero-config map must not invoke adb");
    summary["fixturePlans"] = json!(plans);
    Ok(summary)
}

/// The default map plans the declared activities and starts no device tool (#430).
fn plan(c: &Case, fixture: &Fixture, spy: &Path, log: &Path) -> Result<Value> {
    let project = env::current_dir()?.join(fixture.project);
    let reply = c.expect(
        &[
            ("DUI_ADB", path(spy)),
            ("DUI_CHROMIUM", "/nonexistent/chrome"),
        ],
        &["map", path(&project)],
        0,
    )?;
    assert!(
        !log.try_exists()?,
        "{}: map must not invoke adb",
        fixture.project
    );
    assert!(
        reply.stderr.contains("planned without an emulator"),
        "{}",
        reply.stderr
    );
    let report = reply.json()?;
    assert_eq!(report["surface"], "android-mobile");
    assert_eq!(report.get("browser"), Some(&Value::Null));
    let [activity] = array(&report["androidActivities"]) else {
        return Err(format!("expected one activity: {report}").into());
    };
    for (key, value) in [
        ("name", json!(fixture.name)),
        ("component", json!(fixture.activity)),
        ("className", json!(fixture.class)),
        ("source", json!(MANIFEST)),
        ("line", json!(3)),
        ("exported", json!(true)),
    ] {
        assert_eq!(activity[key], value, "{key}");
    }
    let discovery = &report["screenDiscovery"];
    assert_eq!(discovery["kind"], "android-manifest");
    assert_eq!(discovery["declared"], 1);
    assert_eq!(discovery["capturedCells"], 0);
    let source = &discovery["sources"]["/settings"];
    assert_eq!(source["kind"], "android-activity");
    assert_eq!(source["activity"], fixture.activity);
    assert_eq!(source["file"], MANIFEST);
    assert_eq!(source["line"], 3);
    assert!(
        array(&discovery["limitations"]).iter().any(|line| {
            string(line)
                .to_lowercase()
                .contains("no device or emulator")
        }),
        "{discovery}"
    );
    let coverage = &report["coverage"];
    assert_eq!(coverage["planned"], fixture.widths.len());
    for key in ["captured", "verified", "capturedRenderable"] {
        assert_eq!(coverage[key], 0, "{key}");
    }
    let cells = array(&report["cells"]);
    let widths: Vec<_> = cells.iter().map(|cell| &cell["width"]).collect();
    assert_eq!(json!(widths), json!(fixture.widths));
    for cell in cells {
        assert_eq!(cell["path"], "/settings");
        assert_eq!(cell["status"], "unverified");
        assert_eq!(cell["reason"], "not-rendered");
        assert!(
            cell["image"].as_str().unwrap_or_default().is_empty(),
            "{cell}"
        );
    }
    let graph = read(Path::new(string(&report["output"])).join("graph.json"))?;
    assert_eq!(graph["screenDiscovery"]["kind"], "android-manifest");
    let screen = find(&graph["nodes"], "id", "route:/settings");
    assert_eq!(screen["kind"], "screen");
    assert_eq!(screen["name"], fixture.activity);
    assert_eq!(screen["location"], json!({"file":MANIFEST,"line":3}));

    let missing = mobile::unrenderable(
        c,
        &[MISSING],
        &["map", path(&project), "--capture"],
        "android-mobile",
        "no-android-emulator",
    )?;
    Ok(json!({
        "fixture": fixture.project,
        "activity": fixture.activity,
        "planned": coverage["planned"],
        "captured": coverage["captured"],
        "captureMissingReason": missing,
    }))
}

/// A project without `dui.json` still lists every declared activity.
fn without_manifest(c: &Case, spy: &Path) -> Result {
    let project = c.dir.path().join("zero-config-android");
    let main = project.join("app/src/main");
    fs::create_dir_all(&main)?;
    fs::write(
        project.join("app/build.gradle.kts"),
        "android { namespace = \"com.example.zero\" }\n",
    )?;
    fs::write(
        main.join("AndroidManifest.xml"),
        include_str!("android/AndroidManifest.xml"),
    )?;
    let map = c
        .expect(&[("DUI_ADB", path(spy))], &["map", path(&project)], 0)?
        .json()?;
    assert_eq!(map["surface"], "android-mobile");
    let components: Vec<_> = array(&map["androidActivities"])
        .iter()
        .map(|activity| string(&activity["component"]))
        .collect();
    assert_eq!(
        components,
        [
            "com.example.zero/.MainActivity",
            "com.example.zero/.SettingsActivity"
        ]
    );
    let cells: Vec<_> = array(&map["cells"])
        .iter()
        .map(|cell| ["path", "status", "reason"].map(|key| string(&cell[key])))
        .collect();
    assert_eq!(
        cells,
        [
            ["/MainActivity", "unverified", "not-rendered"],
            ["/SettingsActivity", "unverified", "not-rendered"],
        ]
    );
    Ok(())
}
