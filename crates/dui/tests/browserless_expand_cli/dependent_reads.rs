//! Rectangles a script reads before it changes the document.

use crate::expanded::{expanded_root, expanded_text, find_element_by_tag, read_expanded};
use crate::fixture::{run_static_expand, write_static_fixture};

/// The most bytes the host sends back for one live snapshot.
const REPLY_LIMIT: usize = 262_144;
/// Every sibling costs a cascade and a layout in each round, but the reply only has to be large.
/// Long element paths make it large with few siblings.
const SIBLINGS: usize = 300;

#[test]
fn dependent_rectangle_is_retained_when_optional_siblings_exceed_the_reply_limit() {
    // The paths alone exceed the limit, whatever the reply says about each sibling.
    let path_bytes = 900;
    assert!(SIBLINGS * path_bytes > REPLY_LIMIT);
    check_large_rectangle_reply(path_bytes, true);
}

#[test]
fn dependent_rectangle_in_the_same_document_survives_an_oversized_reply() {
    // With all metrics of the siblings the reply exceeds the limit, with their rectangles alone
    // it does not.
    let path_bytes = 650;
    assert!(SIBLINGS * path_bytes < REPLY_LIMIT);
    check_large_rectangle_reply(path_bytes, false);
}

fn check_large_rectangle_reply(path_bytes: usize, mutate: bool) {
    let dir = tempfile::tempdir().expect("dir");
    // Element names of a hundred bytes and more, each with its position in the path.
    const LEVELS: usize = 5;
    let name = format!("x-{}", "a".repeat(path_bytes / LEVELS - 6));
    let siblings = format!(
        "{}{}{}",
        format!("<{name}>").repeat(LEVELS),
        "<div></div>".repeat(SIBLINGS),
        format!("</{name}>").repeat(LEVELS)
    );
    let update = if mutate {
        "next.style.width = (first.width + 5) + 'px';"
    } else {
        ""
    };
    write_static_fixture(
        dir.path(),
        &format!(
            r#"
        const ctx = document.getElementById('chart').getContext('2d');
        const first = document.getElementById('first').getBoundingClientRect();
        ctx.createLinearGradient(0, 0, first.width, first.height);
        const next = document.getElementById('second');
        {update}
        const second = next.getBoundingClientRect();
        ctx.createLinearGradient(0, 0, second.width, second.height);
        document.getElementById('tab').textContent = 'Measured ' + second.width;
        "#
        ),
        &format!(
            r#"<style>#first{{width:123px;height:41px}} #second{{width:92px;height:20px}} {name}{{display:block}}</style><div id="first"><canvas id="chart"></canvas></div><div id="second"></div>{siblings}<script src="./site.js"></script>"#
        ),
    );
    let out = dir.path().join("out.json");
    let report = dir.path().join("report.json");
    let (response, stderr) = run_static_expand(
        dir.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("path"),
        ],
    );
    let raw = read_expanded(&report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {} {}",
        response["execution"]["reason"], raw["layoutBridge"]
    );
    assert_eq!(raw["layoutBridge"]["recoveredRectangleSites"], 2);
    let root = expanded_root(&out, "index.html#document");
    assert_eq!(
        expanded_text(find_element_by_tag(&root, "button").expect("tab")),
        if mutate {
            "Measured 128"
        } else {
            "Measured 92"
        }
    );
}

#[test]
fn dependent_size_reads_are_measured_before_mutation_and_confirmed_independently() {
    for (css, success) in [("", true), ("content-visibility:auto", false)] {
        let dir = tempfile::tempdir().expect("dir");
        write_static_fixture(
            dir.path(),
            r#"
            const ctx = document.querySelector('canvas').getContext('2d');
            const first = document.getElementById('first').getBoundingClientRect();
            ctx.createLinearGradient(0,0,first.width,first.height);
            const next = document.getElementById('next');
            next.style.width = (first.width + 1) + 'px';
            const sizes = [next.offsetWidth, next.offsetHeight, next.clientWidth, next.clientHeight];
            next.style.width = '200px';
            sizes.push(next.offsetWidth);
            ctx.createLinearGradient(...sizes.slice(0,4));
            document.getElementById('tab').textContent = sizes.join(',');
            "#,
            &format!(
                r#"<style>#first{{width:120px;height:20px}} #next{{height:23px;{css}}}</style><div id="first"><canvas></canvas></div><div id="next"></div><script src="./site.js"></script>"#
            ),
        );
        let out = dir.path().join("out.json");
        let report = dir.path().join("report.json");
        let (response, stderr) = run_static_expand(
            dir.path(),
            &out,
            &[
                "--execute",
                "--execution-report",
                report.to_str().expect("path"),
            ],
        );
        let raw = read_expanded(&report);
        let bridge = &raw["layoutBridge"];
        if success {
            assert_eq!(
                response["execution"]["status"], "executed",
                "{stderr} {response} {bridge}"
            );
            assert_eq!(bridge["recoveredRectangleSites"], 1);
            assert_eq!(bridge["recoveredSizeReads"], 5);
            let root = expanded_root(&out, "index.html#document");
            assert_eq!(
                expanded_text(find_element_by_tag(&root, "button").expect("tab")),
                "121,23,121,23,200"
            );
        } else {
            assert_eq!(response["execution"]["status"], "execution-failed");
            assert!(bridge.get("recoveredSizeReads").is_none());
            assert_eq!(bridge["rectangleRetry"]["confirmedSites"], 1);
        }
    }
}

#[test]
fn dependent_rectangle_reads_need_fresh_evidence_for_each_path() {
    for (second, repeats, success) in [
        ("width:97px", 1, true),
        ("width:97px;content-visibility:auto", 1, false),
        ("width:97px", 7, false),
    ] {
        let dir = tempfile::tempdir().expect("dir");
        write_static_fixture(
            dir.path(),
            &format!(
                r#"
            const ctx = document.getElementById('chart').getContext('2d');
            const first = document.getElementById('first').getBoundingClientRect();
            ctx.createLinearGradient(0,0,first.width,first.height);
            const next = document.getElementById('second');
            let second;
            for (let i = 0; i < {repeats}; i++) {{
                next.style.height = (first.height + 7 + i) + 'px';
                if (i === 5) {{
                    next.setAttribute('data-new', '1');
                    next.getBoundingClientRect();
                    next.removeAttribute('data-new');
                    next.style.height = (first.height + 7) + 'px';
                    // Restoring a known document must still recover its box.
                    const restored = next.getBoundingClientRect();
                    ctx.createLinearGradient(0,0,restored.width,restored.height);
                    next.style.height = (first.height + 7 + i) + 'px';
                }}
                second = next.getBoundingClientRect();
                ctx.createLinearGradient(0,0,second.width,second.height);
            }}
            document.getElementById('tab').textContent='Measured '+first.width+' '+second.width+' '+second.height;
            "#
            ),
            &format!(
                r#"<style>#first{{width:123px;height:41px}} #second{{{second}}}</style><div id="first"><canvas id="chart"></canvas></div><div id="second"></div><script src="./site.js"></script>"#
            ),
        );
        let out = dir.path().join("out.json");
        let report = dir.path().join("report.json");
        let (response, stderr) = run_static_expand(
            dir.path(),
            &out,
            &[
                "--execute",
                "--execution-report",
                report.to_str().expect("path"),
            ],
        );
        let raw = read_expanded(&report);
        if success {
            assert_eq!(
                response["execution"]["status"], "executed",
                "{stderr} {response}"
            );
            assert_eq!(raw["layoutBridge"]["recoveredRectangleSites"], 2);
            let root = expanded_root(&out, "index.html#document");
            assert_eq!(
                expanded_text(find_element_by_tag(&root, "button").expect("tab")),
                "Measured 123 97 48"
            );
        } else {
            assert_eq!(response["execution"]["status"], "execution-failed");
            let retry = &raw["layoutBridge"]["rectangleRetry"];
            let misses = &retry["rectangleMisses"];
            assert_eq!(misses["noReply"], 0, "{retry}");
            if repeats > 6 {
                assert_eq!(retry["snapshots"], 6);
                assert_eq!(misses["layoutLimit"], 2, "{retry}");
                assert_eq!(misses["missingBox"], 0, "{retry}");
                assert_eq!(retry["unresolvedDependentSnapshots"], 0, "{retry}");
            } else {
                assert_eq!(misses["layoutLimit"], 0, "{retry}");
                assert_eq!(misses["missingBox"], 1, "{retry}");
                assert_eq!(retry["unresolvedDependentSnapshots"], 1, "{retry}");
                assert_eq!(retry["unresolvedSiteSnapshots"], 0, "{retry}");
                assert!(
                    retry["layoutIssues"]
                        .as_array()
                        .is_some_and(|issues| !issues.is_empty()),
                    "{retry}"
                );
            }
            assert!(raw["layoutBridge"].get("recoveredRectangleSites").is_none());
        }
    }
}

#[test]
fn static_document_retries_script_failures_only_with_live_finite_rectangles() {
    for (css, extra, recovered) in [
        ("#panel {width:124px;height:52px}", "", true),
        (
            "#panel {width:124px;height:52px;content-visibility:auto}",
            "",
            false,
        ),
        (
            "#panel {width:124px;height:52px}",
            "throw Error('unrelated');",
            false,
        ),
    ] {
        let dir = tempfile::tempdir().expect("dir");
        write_static_fixture(
            dir.path(),
            &format!(
                r#"
            // These insertions precede the mutation observer checkpoint.
            const statusBox=document.createElement('div');
            statusBox.setAttribute('role','status');
            document.body.append(statusBox);
            const overlay=document.createElement('div');
            overlay.className='overlay';
            document.querySelector('main').append(overlay);
            const panel=document.getElementById('panel');
            const bounds=panel.getBoundingClientRect();
            const ctx=document.getElementById('chart').getContext('2d');
            ctx.createLinearGradient(0,0,bounds.width,bounds.height);
            panel.style.width='217px';
            {extra}
            document.getElementById('tab').textContent='Measured '+bounds.width+' by '+bounds.height;
        "#
            ),
            &format!(
                r#"<style>{css}</style><div id="panel"><canvas id="chart"></canvas></div><script src="./site.js"></script>"#
            ),
        );
        let out = dir.path().join("out.json");
        let report = dir.path().join("report.json");
        let (response, stderr) = run_static_expand(
            dir.path(),
            &out,
            &[
                "--execute",
                "--execution-report",
                report.to_str().expect("report"),
            ],
        );
        let raw = read_expanded(&report);
        if recovered {
            assert_eq!(
                response["execution"]["status"], "executed",
                "{response} {stderr} {}",
                raw["measurementReads"]
            );
            assert_eq!(raw["layoutBridge"]["recoveredRectangleSites"], 1);
            assert!(raw["layoutBridge"].get("rectangleRetry").is_none());
            assert_eq!(raw["documentScripts"]["runtimeContainerCount"], 1);
            assert_eq!(raw["documentScripts"]["runtimeAccessibilityCount"], 1);
            assert_eq!(
                response["execution"]["verification"]["reason"],
                "runtime-only-document-elements"
            );
            assert_eq!(raw["documentScripts"]["failures"], serde_json::json!([]));
            let root = expanded_root(&out, "index.html#document");
            assert_eq!(
                expanded_text(find_element_by_tag(&root, "button").expect("tab")),
                "Measured 124 by 52"
            );
        } else {
            assert_eq!(
                response["execution"]["status"], "execution-failed",
                "{css} {extra} {response}"
            );
            assert_eq!(response["execution"]["fallback"], "static-labelled");
            assert!(raw["layoutBridge"]["recoveredRectangleSites"].is_null());
            let retry = &raw["layoutBridge"]["rectangleRetry"];
            assert_eq!(retry["requestedSites"], 1, "{retry}");
            assert_eq!(retry["probeSucceeded"], false, "{retry}");
            assert_eq!(
                retry["confirmedSites"],
                u64::from(!extra.is_empty()),
                "{retry}"
            );
            assert_eq!(
                retry["nonFiniteAnswers"],
                u64::from(extra.is_empty()),
                "{retry}"
            );
            assert!(
                raw["documentScripts"]["failures"][0]["message"]
                    .as_str()
                    .is_some_and(|s| s.contains("createLinearGradient"))
            );
            assert!(!retry.to_string().contains("unrelated"));
        }
    }
}
