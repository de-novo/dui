//! The recorded files are the expected output: their own rows, given back as a host prints them,
//! must make the same bytes. Stand-ins for Xcode check the commands. No test runs a real host.
use super::*;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn fixture(file: &str) -> (String, Json) {
    let text = fs::read_to_string(root().join(file)).expect(file);
    let value = json::parse(text.as_bytes()).expect(file);
    (text, value)
}
/// The versions stand between a mark and the next sentence of the source line.
fn versions(value: &Json, before: &str, after: &str) -> String {
    let source = value["source"].str().expect("source");
    let (_, rest) = source.split_once(before).expect("mark");
    rest.split_once(after).expect("end of versions").0.into()
}

#[test]
fn recorded_files_are_what_their_own_rows_make() {
    let check = |file, format: fn(&Json, &str) -> Result<Recorded>, own: &str, marks: [&str; 2]| {
        let (text, value) = fixture(file);
        let facts = if own.is_empty() { &value } else { &value[own] };
        let made = format(facts, &versions(&value, marks[0], marks[1])).expect(file);
        assert_eq!(made.file, file);
        assert!(made.text == text, "{file} differs from its own rows");
        assert!(format(&Json::Null, "").is_err(), "{file} without rows");
        made.says
    };
    let (catalyst, sdk) = ("Mac Catalyst, ", "macOS SDK ");
    let says = [
        check(
            "fixtures/native-motion/copy-delay.json",
            copy_delay,
            "",
            [catalyst, ". A square"],
        ),
        check(
            "fixtures/native-motion/tile-fade.json",
            tile_fade,
            "rows",
            [catalyst, ". at:"],
        ),
        check(
            "fixtures/native-glass/joins.json",
            glass_joins,
            "cases",
            [catalyst, ". pieces:"],
        ),
        check(
            "fixtures/native-corners/continuous.json",
            continuous_corners,
            "",
            [sdk, ". radii:"],
        ),
        check(
            "fixtures/native-corners/swiftui-shapes.json",
            swiftui_shapes,
            "",
            [sdk, ". path:"],
        ),
    ];
    assert!(says[3].ends_with(" cases, 1.528665 radii"), "{}", says[3]);
    assert!(says.iter().all(|one| !one.starts_with("0 ")), "{says:?}");
}

#[test]
fn numbers_and_text_of_a_host_are_written_shortest() {
    let facts = br#"[{"at":[1.0,0.34900000000000003,-0,1e-7,5E+21],"name":"a\/b"}]"#;
    let made = tile_fade(&json::parse(facts).expect("facts"), "Xcode 1").expect("rows");
    let row = r#"{"at":[1,0.34900000000000003,0,1e-7,5e+21],"name":"a/b"}"#;
    assert!(
        made.text.ends_with(&format!("\"rows\": [\n{row}\n]}}\n")),
        "{}",
        made.text
    );
}

#[test]
fn frames_go_beside_their_layouts() {
    let (text, value) = fixture(FRAMES);
    let mut frames = Json::Obj(Vec::new());
    for (name, one) in value["cases"].entries() {
        frames.set(name.as_str(), &one["frames"]);
    }
    assert!(
        framed(&value, &frames) == text,
        "the fixture differs from its own frames"
    );
    let asked = asked(&value).expect("question");
    let names: Vec<_> = asked
        .entries()
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(names, ["view", "kinds", "cases"]);
    let kinds = asked["kinds"].strings().expect("kinds");
    assert!(kinds.contains(&"h"), "{kinds:?}");
    let distinct: BTreeSet<_> = kinds.iter().collect();
    assert_eq!(distinct.len(), kinds.len());
}

/// What UIKit shows, in the form of uikit-names.swift.
fn shown() -> Json {
    let accessories = |rows: &[(&str, &[&str])]| {
        let mut out = Json::Obj(Vec::new());
        for (name, symbols) in rows {
            out.set(*name, obj! {"symbols" => symbols.to_vec()});
        }
        out
    };
    let (_, tables) = fixture("rules/input/content.v1.json");
    let mut tabs = Json::Obj(Vec::new());
    for (name, one) in tables["platforms"]["ios"]["entries"]["tabBarItem"].entries() {
        let symbols = vec![one["icon"]["arguments"]["systemName"].clone()];
        tabs.set(
            name.as_str(),
            obj! {"label" => &one["label"], "symbols" => symbols},
        );
    }
    obj! {
        "tabBarItem" => tabs,
        "searchTab" => obj! {"search" => obj! {"label" => "Search", "symbols" => vec!["magnifyingglass"]}},
        "cellAccessory" => accessories(&[
            ("none", &[]),
            ("disclosureIndicator", &["chevron.forward"]),
            ("checkmark", &["checkmark"]),
            ("detailButton", &["info.circle"]),
            ("detailDisclosureButton", &["info.circle", "chevron.forward"]),
        ]),
        "UICellAccessory" => accessories(&[
            ("disclosureIndicator", &["chevron.forward"]),
            ("popUpMenu", &["chevron.up.chevron.down"]),
        ]),
    }
}

#[test]
fn each_table_of_names_is_compared() {
    let (_, tables) = fixture("rules/input/content.v1.json");
    names(&tables, &shown()).expect("the same names");
    let wrong = obj! {"symbols" => vec!["star"]};
    for (table, name, place) in [
        ("tabBarItem", "more", "tabBarItem"),
        ("tabBarItem", "unlisted", "tabBarItem"),
        ("searchTab", "search", "searchTab"),
        ("cellAccessory", "none", "cellAccessory"),
        ("UICellAccessory", "popUpMenu", "popUpMenu"),
        // The table draws this one as a control, so it lists no symbols.
        (
            "UICellAccessory",
            "multiselect",
            "the table has no content for UIKit.UICellAccessory.multiselect",
        ),
    ] {
        let mut shown = shown();
        let mut changed = shown[table].clone();
        changed.set(name, &wrong);
        shown.set(table, changed);
        let error = names(&tables, &shown).expect_err(name).to_string();
        assert!(error.starts_with(place), "{error}");
    }
}

/// The same value with the keys of each object from last to first.
fn turned(value: &Json) -> Json {
    match value {
        Json::Obj(entries) => {
            let entries = entries.iter().rev();
            Json::Obj(
                entries
                    .map(|(name, one)| (name.clone(), turned(one)))
                    .collect(),
            )
        }
        Json::Arr(items) => Json::Arr(items.iter().map(turned).collect()),
        other => other.clone(),
    }
}

#[test]
fn the_order_of_keys_makes_no_difference() {
    let (_, tables) = fixture("rules/input/content.v1.json");
    let other = turned(&shown());
    assert_ne!(other.text(), shown().text());
    names(&tables, &other).expect("the same names");
}

#[test]
fn unknown_requests_are_refused() {
    for args in [
        &[][..],
        &["copy-delay", "--save"],
        &["glyphs"],
        &["a", "--write", "b"],
    ] {
        let args: Vec<_> = args.iter().map(ToString::to_string).collect();
        assert!(record(Path::new("missing"), &args).is_err(), "{args:?}");
    }
}

/// Stand-ins for Xcode in a folder of their own: `swiftc` makes a program that prints the
/// reply, and each command is written down.
#[cfg(unix)]
mod commands {
    use super::*;
    use std::{env, os::unix::fs::PermissionsExt};

    const TOOL: &str = r#"#!/bin/sh
echo "$(basename "$0") $*" >> "$DUI_STAND_IN/log"
case "$*" in
  "$DUI_REFUSED") exit 3 ;;
  *--show-sdk-path) echo /SDK ;;
  *--show-sdk-version) echo 26.5 ;;
  -version) printf 'Xcode 26.6\nBuild version 17F113\n' ;;
  *swiftc*)
    for to in "$@"; do :; done
    printf '#!/bin/sh\necho "host $*" >> "$DUI_STAND_IN/log"\nif [ -n "$2" ] && [ -f "$1" ]; then cat "$1" > "$DUI_STAND_IN/input"; cat "$DUI_STAND_IN/reply" > "$2"; else cat "$DUI_STAND_IN/reply"; fi\n' > "$to"
    chmod +x "$to" ;;
esac
"#;

    /// The commands of one recorder, with the places of this run replaced, and its result.
    fn recorded(name: &str, reply: &str, refused: &str) -> (bool, Vec<String>, tempfile::TempDir) {
        let folder = tempfile::tempdir().expect("folder");
        let at = |path: &str| folder.path().join(path);
        for path in [
            "scripts/platforms/uikit-host/Info.plist",
            "rules/input/content.v1.json",
            FRAMES,
        ] {
            fs::create_dir_all(at(path).parent().expect("parent")).expect("folder");
            fs::copy(root().join(path), at(path)).expect(path);
        }
        for path in [
            "bin",
            "tmp",
            "fixtures/native-motion",
            "fixtures/native-glass",
            "fixtures/native-corners",
        ] {
            fs::create_dir_all(at(path)).expect(path);
        }
        fs::write(at("reply"), reply).expect("reply");
        let path = env::var("PATH").expect("PATH");
        let status = Command::new(env::current_exe().expect("test program"))
            .args([
                "--exact",
                "recorders::tests::commands::one_recorder",
                "--ignored",
            ])
            .current_dir(folder.path())
            .env("PATH", format!("{}:{path}", at("bin").display()))
            .env("TMPDIR", at("tmp"))
            .env("DUI_STAND_IN", folder.path())
            .env("DUI_RECORDER", name)
            .env("DUI_REFUSED", refused)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .expect("recorder");
        let log = fs::read_to_string(at("log")).unwrap_or_default();
        let here = folder.path().display().to_string();
        let place = Regex::new(r"ROOT/tmp/[^/ ]+/").expect("pattern");
        let log = log.replace(&here, "ROOT");
        let log = place
            .replace_all(&log, "TMP/")
            .lines()
            .map(str::to_owned)
            .collect();
        (status.success(), log, folder)
    }

    #[test]
    #[ignore = "the tests of the commands start it with stand-ins for Xcode"]
    fn one_recorder() {
        let name = env::var("DUI_RECORDER").expect("a recorder");
        let root = env::current_dir().expect("folder");
        // Create executable files in this isolated child. A sibling test spawning
        // while the parent writes a tool can inherit the writer and block exec on Linux.
        for tool in ["xcrun", "codesign", "xcodebuild"] {
            let path = root.join("bin").join(tool);
            fs::write(&path, TOOL).expect("tool");
            fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("mode");
        }
        record(&root, &[name, "--write".into()]).expect("record");
    }

    fn catalyst_log(name: &str, bundle: &str, optimized: &str) -> Vec<String> {
        vec![
            "xcrun --sdk macosx --show-sdk-path".into(),
            format!(
                "xcrun --sdk macosx swiftc {optimized}-target arm64-apple-ios26.0-macabi -Fsystem /SDK/System/iOSSupport/System/Library/Frameworks ROOT/scripts/platforms/{name}.swift -o ROOT/target/{bundle}/Contents/MacOS/uikit-host"
            ),
            format!("codesign --sign - --force ROOT/target/{bundle}"),
        ]
    }

    #[test]
    fn catalyst_recorders_build_sign_and_run_one_file() {
        for (name, file, own) in [
            ("copy-delay", "fixtures/native-motion/copy-delay.json", ""),
            ("tile-fade", "fixtures/native-motion/tile-fade.json", "rows"),
            ("glass-joins", "fixtures/native-glass/joins.json", "cases"),
        ] {
            let (text, value) = fixture(file);
            let reply = if own.is_empty() { &value } else { &value[own] };
            let (done, log, folder) = recorded(name, &reply.text(), "");
            assert!(done, "{name}: {log:?}");
            let mut wanted = catalyst_log(name, &format!("uikit-host/{name}.app"), "-O ");
            wanted.extend(
                [
                    "host ",
                    "xcrun --sdk macosx --show-sdk-version",
                    "xcodebuild -version",
                ]
                .map(str::to_owned),
            );
            assert_eq!(log, wanted);
            let made = fs::read_to_string(folder.path().join(file)).expect("fixture");
            assert!(made == text, "{name} wrote another file");
        }
    }

    #[test]
    fn mac_recorders_leave_no_folder_behind() {
        for (name, file, sdk, target) in [
            (
                "continuous-corners",
                "fixtures/native-corners/continuous.json",
                "",
                "",
            ),
            (
                "swiftui-shapes",
                "fixtures/native-corners/swiftui-shapes.json",
                "--sdk macosx ",
                "-target arm64-apple-macos26.0 ",
            ),
        ] {
            let (text, value) = fixture(file);
            let (done, log, folder) = recorded(name, &value.text(), "");
            assert!(done, "{name}: {log:?}");
            assert_eq!(
                log,
                [
                    format!(
                        "xcrun {sdk}swiftc {target}ROOT/scripts/platforms/{name}.swift -o TMP/tool"
                    ),
                    "host ".into(),
                    format!("xcrun {sdk}--show-sdk-version"),
                ]
            );
            let made = fs::read_to_string(folder.path().join(file)).expect("fixture");
            assert!(made == text, "{name} wrote another file");
            let left = fs::read_dir(folder.path().join("tmp"))
                .expect("tmp")
                .count();
            assert_eq!(left, 0, "{name}");
        }
    }

    #[test]
    fn frames_are_asked_and_written() {
        let (text, value) = fixture(FRAMES);
        let mut frames = Json::Obj(Vec::new());
        for (name, one) in value["cases"].entries() {
            frames.set(name.as_str(), &one["frames"]);
        }
        let (done, log, folder) = recorded("appkit-frames", &frames.text(), "");
        assert!(done, "{log:?}");
        assert_eq!(
            log,
            [
                "xcrun --sdk macosx swiftc -target arm64-apple-macos26.0 ROOT/scripts/platforms/appkit-frames.swift -o TMP/frames",
                "host TMP/cases.json TMP/frames.json",
            ]
        );
        let input = fs::read_to_string(folder.path().join("input")).expect("question");
        assert!(input == asked(&value).expect("question").text());
        assert!(fs::read_to_string(folder.path().join(FRAMES)).expect("fixture") == text);
    }

    #[test]
    fn names_are_read_in_english() {
        let (done, log, _folder) = recorded("uikit-names", &shown().text(), "");
        assert!(done, "{log:?}");
        let mut wanted = catalyst_log("uikit-names", "uikit-names/uikit-host.app", "");
        wanted.push("host -AppleLanguages (en)".into());
        assert_eq!(log, wanted);
    }

    #[test]
    fn a_failed_command_ends_the_recording() {
        let (done, log, folder) = recorded("tile-fade", "[]", "--sdk macosx --show-sdk-path");
        assert!(!done);
        assert_eq!(log, ["xcrun --sdk macosx --show-sdk-path"]);
        assert!(
            !folder
                .path()
                .join("fixtures/native-motion/tile-fade.json")
                .exists()
        );
        // An answer without frames leaves the recorded ones as they are.
        let (done, _, folder) = recorded("appkit-frames", "null", "");
        assert!(!done);
        let kept = fs::read_to_string(folder.path().join(FRAMES)).expect("fixture");
        assert!(kept == fixture(FRAMES).0);
        // A host that prints no JSON writes no file.
        let (done, _, folder) = recorded("tile-fade", "", "");
        assert!(!done);
        assert!(
            !folder
                .path()
                .join("fixtures/native-motion/tile-fade.json")
                .exists()
        );
    }
}
