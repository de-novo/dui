//! Reads that depend on text: fonts, line breaks and spacing.

use crate::document_fixture::{
    run_document_app_expand, run_document_app_expand_size, write_document_app_fixture,
};
use crate::expanded::{expanded_root, find_element_by_class, report_json};
use crate::fixture::{
    run_execute_with_report, write_document_inputs_with_overlay_scrollbars, write_fixture,
};
use serde_json::Value;

/// Regression coverage for the M1 corpus gate: font-shaping unknowns must stay
/// scoped to the text measurement they input to.
///
/// 1. `font-language-override` is not consumed anywhere in the pipeline, so at any
///    value it must not block layout reads on non-text boxes at all.
/// 2. Undecided `font-feature-settings` evidence composes into an unresolved
///    `fontFeatures` union only on elements that themselves shape text; containers
///    and probes that carry no loose text keep their geometry proven.
/// 3. An unresolved font-weight or font-size scalar must not fabricate a
///    `fontVariationAxes` error: the scalar declarations already carry their own
///    unresolved state, so container and child boxes stay proven.
///
/// The undecided feature evidence uses `@media (dynamic-range: high)` — the
/// execution viewport cannot decide the feature, so the winning declaration stays
/// unproven exactly as undecided selector or at-rule evidence does in real captures.
/// The unresolved scalar uses container-query units — the computed size cannot
/// resolve without a proven container inline size, the shape real captures produce
/// for fluid typography.
#[test]
fn font_shaping_unknowns_stay_scoped_to_text_measurement() {
    let script = |cases: &str, with_control: bool| {
        format!(
            r#"
const style = document.createElement('style');
style.textContent = '.frame {{ position: relative; }} .probe {{ width: 20px; height: 6px; }} .control {{ position: absolute; top: 0; left: 40px; }} {cases}';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
root.className = 'frame';
const wrap = document.createElement('div');
wrap.className = 'wrap';
const probe = document.createElement('div');
probe.className = 'probe';
if ({with_control}) {{
  const control = document.createElement('span');
  control.className = 'control';
  control.textContent = 'label';
  wrap.appendChild(control);
}}
wrap.appendChild(probe);
root.appendChild(wrap);
document.body.appendChild(root);
const top = probe.getBoundingClientRect().top;
if (top === top) probe.setAttribute('data-top', String(probe.offsetTop));
"#
        )
    };
    let run_case = |cases: &str, with_control: bool| -> (tempfile::TempDir, Value, Value) {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(directory.path(), &script(cases, with_control));
        let out = directory.path().join("out.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(response["status"], "ok", "{stderr} {response}");
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        (directory, root, report_json(&report))
    };
    let assert_probe_proven = |label: &str, root: &Value, report: &Value| {
        assert_eq!(
            report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
            "{label}: {}",
            report["measurementReads"]
        );
        let probe = find_element_by_class(root, "probe").expect("probe");
        assert!(
            probe["props"]["data-top"]["value"].is_string(),
            "{label}: the non-text probe inside the wrapper must keep its proven layout read: {probe}"
        );
    };
    fn declaration<'a>(element: &'a Value, property: &str) -> Option<&'a Value> {
        element["style"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|entry| entry["property"].as_str() == Some(property))
    }

    // font-language-override blocks nothing on non-text boxes, at the initial value
    // or an explicit one, declared on the wrapper or inherited into the probe.
    let (_dir, root, report) = run_case(
        ".wrap { font-language-override: \"ENG\"; } .probe { font-language-override: normal; }",
        true,
    );
    assert_probe_proven("font-language-override", &root, &report);
    let serialized = serde_json::to_string(&root).expect("root json");
    assert!(
        serialized.contains("font-language-override"),
        "the scenario must materialize the unmodeled declaration evidence: {}",
        &serialized[..serialized.len().min(2000)]
    );

    // Undecided font-feature-settings evidence composes into the honest unresolved
    // union on the text-bearing control: the scenario genuinely materializes.
    let ffs_css = "@media (dynamic-range: high) { .wrap { font-feature-settings: \"tnum\"; } }";
    let (_dir, root, _report) = run_case(ffs_css, true);
    let control = find_element_by_class(&root, "control").expect("control");
    let features = declaration(control, "fontFeatures");
    assert!(
        features.is_some_and(|entry| entry["value"]["kind"].as_str() == Some("unresolved")),
        "the text-bearing control must keep the honest unresolved fontFeatures union: {control}"
    );

    // The same undecided evidence inherits into the probe, but the probe shapes no
    // text itself, so nothing is emitted on it and its geometry stays proven. (The
    // control is left out here: its genuinely unproven measurement is a layout
    // unknown in its own right, independent of this regression.)
    let (_dir, root, report) = run_case(ffs_css, false);
    assert_probe_proven("undecided font-feature-settings", &root, &report);
    let probe = find_element_by_class(&root, "probe").expect("probe");
    assert!(
        declaration(probe, "fontFeatures").is_none(),
        "the non-text probe must not be poisoned by the inherited undecided evidence: {probe}"
    );
    let wrap = find_element_by_class(&root, "wrap").expect("wrap");
    assert!(
        declaration(wrap, "fontFeatures").is_none(),
        "the non-text wrapper must not be poisoned by the undecided evidence either: {wrap}"
    );

    // A computed font size in container-query units stays unresolved at expansion
    // time (no container inline size is proven), so the opsz projection cannot
    // compose — exactly the corpus shape where the fabrication poisoned every
    // container. The declaration itself is a proven typed length, so nothing else
    // degrades the layout: the probe must keep its proven read, no fabricated
    // fontVariationAxes error may appear anywhere, and the typed map simply omits
    // the unproven opsz projection.
    let (_dir, root, report) = run_case(".wrap { font-size: 5cqw; }", false);
    assert_probe_proven("unresolved computed font size", &root, &report);
    let serialized = serde_json::to_string(&root).expect("root json");
    assert!(
        !serialized.contains("could not be composed into font variation axes"),
        "no fabricated fontVariationAxes error may appear anywhere in the tree: {}",
        &serialized[..serialized.len().min(2000)]
    );
    let probe = find_element_by_class(&root, "probe").expect("probe");
    let axes = declaration(probe, "fontVariationAxes").expect("typed axes compose");
    let tags: Vec<&str> = axes["value"]["axes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|axis| axis["tag"].as_str())
        .collect();
    assert!(
        !tags.contains(&"opsz") && tags.contains(&"wght"),
        "the unproven opsz projection stays out while proven axes compose: {tags:?}"
    );
}

/// CSS Overflow 4 §webkit-line-clamp: a proven vertical legacy clamp is a block
/// line-clamp container (`maxLines`). Chrome 158 offsetHeight for the nine cases:
/// 20, 40, 20, 40, 20, 40, 20, 20, 20. The horizontal box, the unmodeled content
/// visibility and the visible-overflow clamp stay unknown.
#[test]
fn legacy_clamp_answers_proven_clamps_from_layout() {
    let dir = tempfile::tempdir().expect("tempdir");
    write_fixture(
        dir.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = [
  '.case{position:fixed;top:0;left:0;width:240px}',
  '.label{display:-webkit-box;overflow:hidden;-webkit-box-orient:vertical;-webkit-line-clamp:2;line-height:20px}',
  '.horizontal{-webkit-box-orient:horizontal}',
  '.other{content-visibility:auto}',
  '.narrow{width:32px}',
  '.noclip{overflow:visible}',
  '.one{-webkit-line-clamp:1}'
].join('');
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
document.body.appendChild(root);
for (const [extra, content] of [
  ['', 'Short <span>label</span>'],
  ['', 'First<br>Second'],
  ['one', 'First<br>Second'],
  ['narrow', 'one two three four five six'],
  ['horizontal', 'Short'],
  ['', 'First<div>block</div>'],
  ['other', 'Short'],
  ['noclip', 'Short'],
  ['one', 'First<br><img width="10" height="10">']
]) {
  const panel = document.createElement('section');
  panel.className = 'case';
  panel.innerHTML = '<div class="label ' + extra + '">' + content + '</div>';
  root.appendChild(panel);
  void panel.firstElementChild.offsetHeight;
}
"#,
    );
    let out = dir.path().join("expanded.json");
    let report = dir.path().join("report.json");
    let (response, stderr) = run_execute_with_report(dir.path(), &out, &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let report = report_json(&report);
    let reads = report["measurementReads"]["reads"]
        .as_array()
        .expect("measurements");
    assert_eq!(reads.len(), 9);
    for (index, answer) in [(0, 20), (1, 40), (2, 20), (3, 40), (5, 40), (8, 20)] {
        assert_eq!(reads[index]["answer"], answer, "{index}: {reads:?}");
    }
    for read in [&reads[4], &reads[6], &reads[7]] {
        assert_eq!(read["status"], "unknown", "{read}");
    }
}

#[test]
fn text_indent_reset_only_unblocks_proven_measurements() {
    for (indent, known) in [("0", true), ("0px", true), ("2em", true)] {
        let directory = tempfile::tempdir().expect("tempdir");
        let script = r#"
const sheet = document.createElement('style');
sheet.textContent = '.probe { width: 74px; height: 28px; text-indent: INDENT; }';
document.head.appendChild(sheet);
const probe = document.createElement('main');
probe.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
probe.className = 'probe';
document.body.appendChild(probe);
const measured = probe.offsetWidth;
if (Number.isFinite(measured)) probe.setAttribute('data-width', String(measured));
"#;
        write_fixture(directory.path(), &script.replace("INDENT", indent));
        let out = directory.path().join("out.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(response["execution"]["status"], "executed", "{stderr}");
        let evidence = report_json(&report);
        let read = &evidence["measurementReads"]["reads"][0];
        assert_eq!(read["api"], "offsetWidth");
        assert_eq!(
            read["status"],
            if known { "known" } else { "unknown" },
            "{indent}: {read}"
        );
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let probe = find_element_by_class(&root, "probe").expect("probe");
        assert_eq!(
            probe["props"]["data-width"]["value"].as_str(),
            known.then_some("74")
        );
    }
}

#[test]
fn break_word_uses_each_anonymous_block_including_folded_inline_text() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = 'body { margin: 0; } .words { overflow-wrap: break-word; width: 50px; font: 20px/20px monospace; } .bar { height: 6px; } .probe { height: 2px; }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const words = document.createElement('div');
words.className = 'words';
const label = document.createElement('span');
label.textContent = 'abc';
const bar = document.createElement('div');
bar.className = 'bar';
words.append('a', label, bar, 'abcdefgh');
const probe = document.createElement('div');
probe.className = 'probe';
root.append(words, probe);
document.body.appendChild(root);
const top = probe.getBoundingClientRect().top;
if (Number.isFinite(top)) probe.setAttribute('data-top', String(top));
"#,
    );
    let out = directory.path().join("mixed-lines.json");
    let report = directory.path().join("mixed-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report = report_json(&report);
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let probe = find_element_by_class(&root, "probe").expect("probe");
    assert_eq!(probe["props"]["data-top"]["value"], "66", "{probe}");
}

/// `overflow-wrap: break-word` breaks an otherwise unbreakable word only when it would
/// overflow its line box. The broken lines change the height of following normal flow.
#[test]
fn break_word_breaks_long_words_and_moves_later_reads() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = 'body { margin: 0; } .words { word-wrap: break-word; } .measure { width: 50px; font: 20px/20px monospace; } .probe { width: 20px; height: 6px; }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const words = document.createElement('div');
words.className = 'words';
const measure = document.createElement('div');
measure.className = 'measure';
measure.textContent = 'abcdefghijklmnopq';
words.appendChild(measure);
const probe = document.createElement('div');
probe.className = 'probe';
root.append(words, probe);
document.body.appendChild(root);
const top = probe.getBoundingClientRect().top;
if (top === top) probe.setAttribute('data-top', String(top));
"#,
    );
    let out = directory.path().join("break-word-layout.json");
    let report = directory.path().join("break-word-layout-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report = report_json(&report);
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let probe = find_element_by_class(&root, "probe").expect("probe");
    assert_eq!(probe["props"]["data-top"]["value"], "100", "{probe}");
}

#[test]
fn anywhere_inherits_breaks_and_keeps_unsupported_intrinsic_reads_unknown() {
    for (style, label, inline, expected) in [
        ("", "abcdefghijklmnopq", None, Some("100")),
        (
            "overflow-wrap:normal",
            "abcdefghijklmnopq",
            None,
            Some("20"),
        ),
        ("white-space:nowrap", "abcdefghijklmnopq", None, Some("20")),
        ("letter-spacing:1px", "abc", None, None),
        ("", "한글", None, None),
        ("", "abcdefghijklmnopq", Some(""), Some("100")),
        ("", "abcdefghijklmnopq", Some("padding-left:3px"), None),
        ("", "abcdefghijklmnopq", Some("display:inline-block"), None),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        let content = match inline {
            None => format!("line.textContent = '{label}';"),
            Some(css) => format!(
                "const token = document.createElement('span'); token.style.cssText = '{css}'; token.textContent = '{label}'; line.appendChild(token);"
            ),
        };
        let script = format!(
            r#"
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
root.style.overflowWrap = 'anywhere';
const line = document.createElement('div');
line.className = 'measured-line';
line.style.cssText = 'width:50px;font-size:20px;line-height:20px;font-family:monospace;{style}';
{content}
root.appendChild(line);
document.body.appendChild(root);
line.setAttribute('data-height', String(line.offsetHeight));
"#
        );
        write_fixture(directory.path(), &script);
        let out = directory.path().join("expanded.json");
        let report = directory.path().join("run.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let details = report_json(&report);
        let reads = &details["measurementReads"];
        assert_eq!(
            reads["nonFiniteAnswers"]["count"],
            u64::from(expected.is_none()),
            "{style} {label} {inline:?} {reads}"
        );
        if let Some(height) = expected {
            let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
            assert_eq!(
                find_element_by_class(&root, "measured-line").expect("line")["props"]["data-height"]
                    ["value"],
                height,
                "{style} {label} {root}"
            );
        }
    }
}

#[test]
fn typography_proofs_respect_cascade_text_and_marker_contents() {
    for (css, text, known) in [
        (
            "main { hyphens:auto } main { hyphens:none }",
            "문서 docs",
            true,
        ),
        (
            "main { outline-color:red; outline-offset:1px; box-sizing:initial; max-width:unset; padding:initial; margin:unset }",
            "문서 docs",
            true,
        ),
        (
            "main { outline-color:red; outline-offset:1px; word-spacing:4px }",
            "two words",
            true,
        ),
        (
            "main { word-spacing:4px; text-shadow:-3px 7px 9px blue, 2px 2px red }",
            "two words",
            true,
        ),
        // CSS Text 4 §7.2: a percentage is of the font size.
        ("main { word-spacing:25% }", "two words", true),
        ("main { hyphens:manual }", "no soft hyphen", true),
        // A packaged face is shaped. The proof for estimated advances
        // cannot rule out changes from rendering, synthesis or optical sizing.
        (
            "main { text-rendering:optimizeLegibility; word-spacing:normal }",
            "text run",
            false,
        ),
        (
            "main { word-spacing:normal } span { word-spacing:3px }",
            "text run",
            true,
        ),
        (
            "main { word-spacing:normal } span { word-spacing:25% }",
            "text run",
            true,
        ),
        (
            "main { hyphens:none } span { hyphens:auto }",
            "automatic",
            false,
        ),
        // dui-layout applies soft hyphens under `none` and `manual`, so these reads are
        // proven.
        ("main { hyphens:none }", "soft\u{ad}hyphen", true),
        ("main { hyphens:manual }", "soft\u{ad}hyphen", true),
        (
            "main { font-optical-sizing:auto; font-synthesis:style }",
            "glyphs",
            false,
        ),
        (
            "main { font-optical-sizing:none; font-synthesis:none }",
            "glyphs",
            false,
        ),
        // The bundled face supplies the x-height used by font-size-adjust,
        // including when the child inherits the adjusted font.
        (
            "main { font-optical-sizing:auto; font-size-adjust:0.7 }",
            "glyphs",
            true,
        ),
        // What a base sheet gives every control: the font of the parent, all of it.
        ("span { font:inherit }", "glyphs", true),
        (
            "main { font-size-adjust:0.7 } span { font:inherit }",
            "glyphs",
            true,
        ),
        ("ul { list-style:inside none }", "no marker", true),
        (
            "main { list-style-image:url(dot.png) } ul { list-style:outside none }",
            "reset image",
            true,
        ),
        // A text marker is laid out in the line of the item, in the font of the text.
        ("ul { list-style:inside disc }", "disc", true),
        (
            "ul { list-style:inside none } li::marker {content:'+'}",
            "generated",
            true,
        ),
        ("ul { list-style:none url(dot.png) }", "image", false),
        (
            "ul { list-style:none } li { list-style-image:url(marker.svg) }",
            "image",
            false,
        ),
        (
            "ul { list-style:none } li { list-style-type:decimal }",
            "number",
            true,
        ),
        (
            "ul { list-style:none } li::marker { content:'+' }",
            "generated",
            true,
        ),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        let script = format!(
            r#"
const style = document.createElement('style');
style.textContent = 'ul {{ list-style:none; margin:0; padding:0 }} .probe {{width:20px;height:6px}} ' + {css:?};
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const list = document.createElement('ul');
const item = document.createElement('li');
const span = document.createElement('span');
span.textContent = {text};
item.appendChild(span);
list.appendChild(item);
const probe = document.createElement('div');
probe.className = 'probe';
root.append(list, probe);
document.body.appendChild(root);
const top = probe.getBoundingClientRect().top;
if (Number.isFinite(top)) probe.setAttribute('data-top', String(top));
"#,
            text = serde_json::json!(text)
        );
        write_fixture(directory.path(), &script);
        let out = directory.path().join("typography.json");
        let report = directory.path().join("execution.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{css} {stderr} {response}"
        );
        let reads = &report_json(&report)["measurementReads"];
        assert_eq!(
            reads["nonFiniteAnswers"]["count"] == 0,
            known,
            "{css} {text} {reads}"
        );
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let probe = find_element_by_class(&root, "probe").expect("probe");
        assert_eq!(
            probe["props"]["data-top"]["value"].is_string(),
            known,
            "{css}"
        );
    }
}

#[test]
fn short_balanced_blocks_keep_uniform_line_extents_without_proving_fragments() {
    for (style, words, expected) in [
        ("balance", 2, "40"),
        ("balance;width:140px", 4, "40"),
        ("balance", 3, "60"),
        ("balance", 4, "80"),
        ("balance", 5, "100"),
        ("balance", 6, "120"),
        ("pretty", 2, "40"),
        ("pretty;column-count:2", 3, "NaN"),
        ("balance;column-count:2", 3, "NaN"),
        // Clipping does not move boxes: the clipped height is the explicit 20px
        // and the following block stays directly below it.
        ("balance;height:20px;overflow:hidden", 3, "20"),
    ] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        let html = format!(
            r#"<!doctype html><html><head><style>
body{{margin:0}}section{{width:54px;font:16px/20px monospace;text-wrap:{style}}}
aside{{height:10px}}</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#
        );
        let script = format!(
            r#"
const host=document.querySelector("main");
host.innerHTML="<section>{}</section><aside></aside>";
host.dataset.extent=String(host.firstChild.getBoundingClientRect().height);
host.dataset.top=String(host.lastChild.getBoundingClientRect().top);
"#,
            vec!["word"; words].join(" ")
        );
        write_document_app_fixture(root, &html, &html, &script, &[]);
        let path = root.join("report.json");
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &root.join("expanded.json"),
            &["--execution-report", path.to_str().expect("path")],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let report = report_json(&path);
        let actual = report["html"].as_str().expect("html");
        for attr in ["extent", "top"] {
            assert!(
                actual.contains(&format!("data-{attr}=\"{expected}\"")),
                "{style} {words} {actual}"
            );
        }
    }
}

#[test]
fn pretty_wrap_moves_the_inline_word_and_preserves_the_next_block() {
    for (style, text, line, expected_top) in [
        (
            "text-wrap:pretty",
            "Plan your <span>next</span> trip",
            "1",
            "40",
        ),
        (
            "text-wrap:wrap",
            "Plan your <span>next</span> trip",
            "0",
            "40",
        ),
        (
            "text-wrap:pretty",
            "Plan your <span>next</span> trip today",
            "0",
            "40",
        ),
        // The nowrap mode wins over the shorthand's omitted mode reset, so no
        // line ever wraps and the strategy is inert: one proven line.
        (
            "text-wrap:pretty;white-space:nowrap",
            "Plan your <span>next</span> trip",
            "0",
            "20",
        ),
        (
            "text-wrap:pretty",
            "Plan your <span style='display:inline-block'>next</span> trip",
            "unknown",
            "NaN",
        ),
        (
            "text-wrap:pretty",
            "Plan your <span>next</span><br>trip",
            "unknown",
            "NaN",
        ),
        // Clipping does not move boxes: the span keeps its second-line position
        // and the following block stays directly below the clipped height.
        (
            "text-wrap:pretty;height:20px;overflow:hidden",
            "Plan your <span>next</span> trip",
            "1",
            "20",
        ),
    ] {
        let html = format!(
            r#"<!doctype html><html><head><style>
body{{margin:0}}p{{display:block;margin:0;width:146px;font:16px/20px monospace;{style}}}
aside{{height:10px}}</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#
        );
        let script = format!(
            r#"
const main=document.querySelector('main');
main.innerHTML="<p>{text}</p><aside></aside>";
const word=main.querySelector('span').getBoundingClientRect(),p=main.firstChild.getBoundingClientRect();
main.dataset.line=Number.isFinite(word.top-p.top)?String(Math.round((word.top-p.top)/20)):'unknown';
main.dataset.top=String(main.lastChild.getBoundingClientRect().top);
new IntersectionObserver(([e])=>main.dataset.visible=String(e.isIntersecting)).observe(main.lastChild);
"#
        );
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, &html, &html, &script, &[]);
        let path = root.join("report.json");
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &root.join("expanded.json"),
            &["--execution-report", path.to_str().expect("path")],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let report = report_json(&path);
        let actual = report["html"].as_str().expect("document");
        assert!(
            actual.contains(&format!("data-line=\"{line}\"")),
            "{style} {text} {actual}"
        );
        assert!(
            actual.contains(&format!("data-top=\"{expected_top}\"")),
            "{actual}"
        );
        assert_eq!(
            actual.contains("data-visible=\"true\""),
            line != "unknown",
            "{actual}"
        );
        assert_eq!(report["layoutBridge"]["converged"], true);
    }
}

#[test]
fn split_inline_only_proves_the_union_of_a_single_full_width_block() {
    for (wrapper, css, content, known) in [
        ("a", "text-decoration:inherit", "<img>", true),
        ("span", "", "<section></section>", true),
        ("div", "display:inline", "<section></section>", true),
        ("a", "padding:4px", "<img>", false),
        ("a", "position:relative;left:1px", "<img>", false),
        ("a", "", "<img style=\"width:160px\">", false),
        ("a", "", "<img style=\"margin-left:5px\">", false),
        ("a", "", "<img style=\"transform:translateX(4px)\">", false),
        ("a", "", "before<img>", false),
        ("a", "", "<section></section><img>", false),
    ] {
        let html = format!(
            r#"<!doctype html><html><head><style>
body{{margin:0}}main{{width:300px;margin-left:30px}}
{wrapper}{{{css}}}img,section{{display:block;width:100%;height:100px}}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#
        );
        let script = format!(
            r#"
const main=document.querySelector('main');
main.innerHTML='<{wrapper}>{content}</{wrapper}>';
const target=main.firstChild;
const r=target.getBoundingClientRect();
main.dataset.rect=[r.x,r.y,r.width,r.height].join(',');
main.dataset.other=[target.getClientRects()[0]?.width,target.offsetWidth,target.scrollHeight].join(',');
new IntersectionObserver(([e])=>main.dataset.seen=String(e.isIntersecting)).observe(target);
"#
        );
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, &html, &html, &script, &[]);
        let path = root.join("report.json");
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &root.join("expanded.json"),
            &["--execution-report", path.to_str().expect("path")],
        );
        assert_eq!(response["execution"]["status"], "executed", "{stderr}");
        let report = report_json(&path);
        let actual = report["html"].as_str().expect("document");
        let expected = if known {
            "30,0,300,100"
        } else {
            "NaN,NaN,NaN,NaN"
        };
        assert!(
            actual.contains(&format!("data-rect=\"{expected}\"")),
            "{css} {actual}"
        );
        assert!(
            actual.contains("data-other=\"NaN,NaN,NaN\""),
            "{css} {actual}"
        );
        assert_eq!(actual.contains("data-seen="), known, "{css} {actual}");
        if known {
            assert!(actual.contains("data-seen=\"true\""));
        }
        assert_eq!(report["layoutBridge"]["converged"], true);
    }
}

#[test]
fn responsive_breaks_preserve_the_measured_following_block() {
    for (display, width, expected) in [
        ("block", 360, "64,40,104"),
        ("inline", 360, "64,40,104"),
        ("none", 360, "32,20,52"),
        ("none", 105, "32,20,52"),
        ("inline", 45, "64,40,104"),
    ] {
        let html = format!(
            r#"<!doctype html><html><head><style>
body,h2,p{{margin:0}}h2{{width:{width}px;font:22px/32px monospace;text-wrap:balance}}
br{{display:{display}}}p{{width:360px;font:16px/20px monospace;text-wrap:pretty}}
aside{{height:20px}}</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#
        );
        let script = r#"
const main=document.querySelector('main');
main.innerHTML='<h2>North&nbsp;+&nbsp;<br><span>South</span></h2><p>First <br>Second</p><aside></aside>';
const [h,p,a]=Array.from(main.children,e=>e.getBoundingClientRect());
main.dataset.rect=[h.height,p.height,a.top].join(',');
new IntersectionObserver(([e])=>main.dataset.seen=String(e.isIntersecting)).observe(main.lastChild);
"#;
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, &html, &html, script, &[]);
        let path = root.join("report.json");
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &root.join("expanded.json"),
            &["--execution-report", path.to_str().expect("path")],
        );
        assert_eq!(response["execution"]["status"], "executed", "{stderr}");
        let report = report_json(&path);
        let actual = report["html"].as_str().expect("document");
        assert!(
            actual.contains(&format!("data-rect=\"{expected}\"")),
            "{display} {width} {actual}"
        );
        assert_eq!(
            actual.contains("data-seen=\"true\""),
            !expected.contains("NaN")
        );
        assert_eq!(report["layoutBridge"]["converged"], true);
    }
}

/// Concrete `fontFeatures`/`fontVariationAxes` declarations on inline descendants of a
/// `white-space: pre` block must not defeat the plain preformatted height proof: soft
/// wrapping is suppressed, so shaping inputs cannot make the line count depend on
/// approximate advances, and the explicit uniform line height fixes every fragment's
/// vertical metrics. The first block exercises the default weight projection that
/// expansion composes onto every text-bearing element, the second explicit feature
/// and variation inputs.
#[test]
fn preformatted_height_proof_tolerates_concrete_font_shaping_unions() {
    let html = r#"<!doctype html><html><head><style>
body{margin:0}
main{position:absolute;inset:0}
.scroller{height:100px;overflow:auto}
.pre{white-space:pre;font-size:14px;line-height:20px;margin:0}
.row{display:block}
.shaped{font-feature-settings:"kern" 0;font-variation-settings:"wght" 450}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const host = document.querySelector('main');
function block(id, shaped) {
  const scroller = host.appendChild(document.createElement('div'));
  scroller.className = 'scroller';
  const container = scroller.appendChild(document.createElement('div'));
  container.id = id;
  container.className = shaped ? 'pre shaped' : 'pre';
  for (let i = 0; i < 8; i++) {
    const row = container.appendChild(document.createElement('div'));
    row.className = 'row';
    const first = row.appendChild(document.createElement('span'));
    first.textContent = 'row';
    const second = row.appendChild(document.createElement('span'));
    second.textContent = ' ' + (i + 1);
  }
  return scroller;
}
const firstScroller = block('a', false);
const secondScroller = block('b', true);
document.body.dataset.first = String(firstScroller.scrollHeight);
document.body.dataset.second = String(secondScroller.scrollHeight);
"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, html, html, script, &[]);
    let inputs = write_document_inputs_with_overlay_scrollbars(root);
    let path = root.join("report.json");
    let (response, stderr) = run_document_app_expand_size(
        root,
        "index.html#document",
        1440.0,
        920.0,
        &root.join("expanded.json"),
        &[
            "--execution-report",
            path.to_str().expect("report"),
            "--inputs",
            inputs.to_str().expect("inputs"),
        ],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let document = report["html"].as_str().expect("document");
    assert!(
        document.contains(r#"data-first="160""#),
        "default-projection block: {document}"
    );
    assert!(
        document.contains(r#"data-second="160""#),
        "explicit-input block: {document}"
    );
    let expanded = report_json(&root.join("expanded.json"));
    fn collect_union_declarations(node: &Value, unions: &mut Vec<Value>) {
        if node.get("kind").and_then(Value::as_str) == Some("element") {
            for declaration in node["style"].as_array().into_iter().flatten() {
                if matches!(
                    declaration["property"].as_str(),
                    Some("fontFeatures") | Some("fontVariationAxes")
                ) {
                    unions.push(declaration.clone());
                }
            }
        }
        for child in node["children"].as_array().into_iter().flatten() {
            collect_union_declarations(child, unions);
        }
        if let Some(root) = node.get("root") {
            collect_union_declarations(root, unions);
        }
        for component in node["components"].as_array().into_iter().flatten() {
            collect_union_declarations(component, unions);
        }
    }
    let mut unions = Vec::new();
    collect_union_declarations(&expanded, &mut unions);
    assert!(
        unions.iter().any(|declaration| {
            declaration["property"].as_str() == Some("fontVariationAxes")
                && declaration["value"]["kind"].as_str() == Some("fontVariationAxes")
                && declaration["value"]["axes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|axis| axis["tag"].as_str() == Some("wght"))
        }),
        "concrete axes unions must land on the inline spans: {unions:?}"
    );
    assert!(
        unions.iter().any(|declaration| {
            declaration["property"].as_str() == Some("fontFeatures")
                && declaration["value"]["kind"].as_str() == Some("fontFeatures")
                && declaration["value"]["settings"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|setting| setting["tag"].as_str() == Some("kern"))
        }),
        "explicit kern input must compose into a concrete union: {unions:?}"
    );
    let reads = report["measurementReads"]["reads"]
        .as_array()
        .expect("measurement reads");
    let heights = reads
        .iter()
        .filter(|read| read["api"] == "scrollHeight")
        .collect::<Vec<_>>();
    assert_eq!(
        heights.len(),
        2,
        "the script reads both scroller heights: {reads:?}"
    );
    for read in &heights {
        assert_eq!(read["status"], "known", "{reads:?}");
        assert_eq!(read["answer"], 160, "{reads:?}");
    }
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{reads:?}"
    );
}
