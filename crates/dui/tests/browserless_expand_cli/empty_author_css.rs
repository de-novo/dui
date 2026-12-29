//! A known empty author cascade and an unreadable sheet give different box evidence.

use crate::expanded::{expanded_root, find_element_by_tag, literal_prop, report_json};
use serde_json::Value;
use std::{fs, path::Path, process::Command};

fn run(command: &mut Command) -> Value {
    let output = command.output().expect("dui runs");
    assert!(
        output.status.success(),
        "{command:?} failed with {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("CLI summary")
}

fn declaration<'a>(node: &'a Value, name: &str) -> &'a Value {
    node["style"]
        .as_array()
        .expect("styles")
        .iter()
        .find(|style| style["property"] == name)
        .expect("modeled declaration")
}

fn check_page(head: &str, css: Option<&str>, expected: &str, empty: bool) {
    check_update(head, css, "", expected, empty);
}

fn check_update(head: &str, css: Option<&str>, update: &str, expected: &str, empty: bool) {
    check_files(head, css, None, update, expected, empty);
}

fn check_files(
    head: &str,
    css: Option<&str>,
    other: Option<&str>,
    update: &str,
    expected: &str,
    empty: bool,
) {
    let site = tempfile::tempdir().expect("site");
    let root = site.path();
    let dist = root.join("dist");
    let home = root.join("home");
    fs::create_dir(&dist).expect("build directory");
    fs::create_dir(&home).expect("isolated home");
    fs::write(
        dist.join("index.html"),
        format!(
            r#"<!doctype html><html><head>{head}</head><body><main></main>
<script type="module" src="/main.js"></script></body></html>"#
        ),
    )
    .expect("page");
    if let Some(css) = css {
        fs::write(dist.join("app.css"), css).expect("local sheet");
    }
    if let Some(other) = other {
        fs::create_dir(dist.join("other")).expect("other directory");
        fs::write(dist.join("other/app.css"), other).expect("other sheet");
    }
    fs::write(
        dist.join("main.js"),
        format!(
            r#"
{update}
const main = document.querySelector('main');
const box = document.createElement('div');
box.style.width = '160px';
box.style.height = '24px';
main.appendChild(box);
main.setAttribute('data-size', String(box.getBoundingClientRect().width));
"#
        ),
    )
    .expect("built client");

    let cli = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_dui"));
        command.env("HOME", &home).env("DUI_OFFLINE", "1");
        command
    };
    let mapped = run(cli().arg("map").arg(&dist));
    let model = Path::new(mapped["output"].as_str().expect("archive")).join("source-model.json");
    let component = "index.html#document";
    for (width, height) in [(390, 844), (1440, 920)] {
        let out = root.join(format!("expanded-{width}.json"));
        let report = root.join(format!("report-{width}.json"));
        let summary = run(cli()
            .arg("expand")
            .arg(&model)
            .args(["--screen", "route:/", "--width"])
            .arg(width.to_string())
            .arg("--height")
            .arg(height.to_string())
            .arg("--execute")
            .arg("--execution-report")
            .arg(&report)
            .arg("--out")
            .arg(&out));
        assert_eq!(summary["execution"]["status"], "executed", "{summary}");
        let tree = expanded_root(&out, component);
        let main = find_element_by_tag(&tree, "main").expect("main");
        let case = format!("{head} {css:?} at {width}x{height}");
        assert_eq!(literal_prop(main, "data-size"), Some(expected), "{case}");
        let expanded = report_json(&out);
        let style = &expanded["documentStyle"]["styleEvidence"][0];
        assert_eq!(style["screen"], "route:/");
        let observed = style["observed"].as_array().expect("input hints");
        assert!(
            observed.iter().any(|hint| hint == "unproven-script"),
            "{case}"
        );
        assert_eq!(
            observed.iter().any(|hint| hint == "no-author-style-rules"),
            empty,
            "{case}"
        );
        if empty {
            let display = declaration(&tree, "display");
            assert_eq!(display["from"]["syntax"], "userAgent");
            assert_eq!(
                display["from"]["location"]["file"],
                "dui-css/rules/html-user-agent.v1.css"
            );
            let box_node = find_element_by_tag(main, "div").expect("inline box");
            let width = declaration(box_node, "width");
            assert_eq!(width["from"]["syntax"], "inline");
            assert_eq!(width["value"]["value"], 160);
            if !head.is_empty() {
                let sheet = &style["readableStylesheets"][0];
                assert!(sheet["cascadeFile"].is_string(), "{case}: {sheet}");
                if head == LINK {
                    assert_eq!(sheet["href"], "/app.css");
                    assert_eq!(sheet["file"], "app.css");
                }
            }
        }
        let evidence = report_json(&report);
        let misses = &evidence["measurementReads"]["nonFiniteAnswers"]["count"];
        if expected == "NaN" {
            assert!(misses.as_u64().is_some_and(|n| n > 0), "{case}");
        } else {
            assert_eq!(misses.as_u64(), Some(0), "{case}");
        }
    }
}

const LINK: &str = r#"<link rel="stylesheet" href="/app.css">"#;

#[test]
fn inline_box_width_needs_no_matching_author_rule() {
    check_page("", None, "160", true);
    check_page("<style>/* empty */</style>", None, "160", true);
    check_page(
        "<style>/* first */</style><style>/* second */</style>",
        None,
        "160",
        true,
    );
    for css in ["", "/* empty */"] {
        check_page(LINK, Some(css), "160", true);
    }
    check_page(LINK, Some("aside { display: none }"), "160", false);
}

#[test]
fn source_ranges_come_from_the_style_owner_before_dom_normalization() {
    for head in [
        "<title>/* empty */</title><style>/* empty */</style>",
        "<title>/* empty */</title><style>/* empty */</style><style>/* empty */</style>",
        "<title>폭🌤</title><STYLE data-label='폭🌤'>\r\n/* empty */\r\n</STYLE>",
    ] {
        check_page(head, None, "160", true);
    }
}

#[test]
fn one_link_cannot_stand_in_for_another_link_to_the_same_file() {
    for second in ["/app.css?v=2", "/app.css?v=1", "./app.css?v=1"] {
        let head = format!(
            r#"<link rel="stylesheet" href="/app.css?v=1"><link id="second" rel="stylesheet" href="{second}">"#
        );
        check_page(&head, Some(""), "160", true);
        check_update(
            &head,
            Some(""),
            "document.getElementById('second').remove();",
            "NaN",
            false,
        );
    }
}

#[test]
fn changing_the_owner_or_dropping_an_empty_block_leaves_a_gap() {
    check_update(
        r#"<link rel="stylesheet" href="/app.css?v=1"><link rel="stylesheet" href="/app.css?v=2">"#,
        Some(""),
        "const [a,b] = document.querySelectorAll('link'); [a.href,b.href] = [b.href,a.href];",
        "NaN",
        false,
    );
    check_update(
        "<style></style><style>/* empty */</style>",
        None,
        "document.querySelector('style').remove();",
        "NaN",
        false,
    );
}

#[test]
fn a_relative_link_must_still_address_the_original_sheet() {
    const RELATIVE: &str = r#"<link rel="stylesheet" href="app.css">"#;
    let add_base = "const base = document.createElement('base'); base.href = '/other/'; document.head.prepend(base);";
    let hidden = "div { display: none }";
    check_files(RELATIVE, Some(hidden), Some(""), add_base, "NaN", false);
    check_files(
        &format!(r#"<base href="/other/">{RELATIVE}"#),
        Some(""),
        Some(hidden),
        "document.querySelector('base').remove();",
        "NaN",
        false,
    );
    check_files(LINK, Some(""), Some(hidden), add_base, "160", true);
    check_files(RELATIVE, Some(""), Some(hidden), "", "160", true);
}

#[test]
fn missing_sheet_could_hide_the_box() {
    for css in [None, Some("@import 'missing.css';"), Some("/* unfinished")] {
        check_page(LINK, css, "NaN", false);
    }
}
