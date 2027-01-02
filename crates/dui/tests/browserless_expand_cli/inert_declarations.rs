//! Declarations that cannot change a size do not block reads.

use crate::expanded::{
    expanded_root, final_layout_evidence, find_element_by_class, find_element_by_tag, report_json,
};
use crate::fixture::{
    execute_probe_element_fixture, execute_probe_fixture, run_execute_with_report, write_fixture,
};
use serde_json::Value;

/// Spec-inert unmodeled winners remain cascade evidence, but they no longer make an
/// otherwise proven box unreadable. `spacing-leaf` also covers display applicability:
/// a non-initial inherited value on a leaf cannot inherit into any element descendant.
#[test]
fn spec_inert_unmodeled_declarations_unblock_layout_reads() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = [
  '.paint{width:40px;height:10px;overflow-anchor:none}',
  '.line{width:41px;height:10px;line-break:auto}',
  '.indent{width:42px;height:10px;text-indent:0}',
  '.spacing-zero{width:43px;height:10px;border-spacing:0px}',
  '.spacing-leaf{display:block;width:44px;height:10px;border-spacing:2px}'
].join('');
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
document.body.appendChild(root);
for (const className of ['paint', 'line', 'indent', 'spacing-zero', 'spacing-leaf']) {
  const probe = document.createElement('div');
  probe.className = className;
  root.appendChild(probe);
}
for (const probe of root.children) {
  const width = probe.offsetWidth;
  if (Number.isFinite(width)) probe.setAttribute('data-width', String(width));
}
"#,
    );
    let out = directory.path().join("spec-inert.json");
    let report = directory.path().join("spec-inert-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let evidence = report_json(&report);
    assert_eq!(
        evidence["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        evidence["measurementReads"]
    );
    assert!(
        response["execution"]["verification"].is_null(),
        "{response}"
    );
    let reads = evidence["measurementReads"]["reads"]
        .as_array()
        .expect("measurement reads");
    assert_eq!(reads.len(), 5, "{reads:?}");
    for (read, answer) in reads.iter().zip([40.0, 41.0, 42.0, 43.0, 44.0]) {
        assert_eq!(read["api"], "offsetWidth");
        assert_eq!(read["status"], "known", "{read}");
        assert_eq!(read["answer"], answer, "{read}");
    }

    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let line = find_element_by_class(&root, "line").expect("line");
    assert_eq!(line["props"]["data-width"]["value"], "41", "{line}");
    assert!(
        line["style"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|entry| entry["property"] == "lineBreakStrictness"),
        "{line}"
    );
    let element = find_element_by_class(&root, "paint").expect("paint");
    assert_eq!(element["props"]["data-width"]["value"], "40", "{element}");
    let entries: Vec<&Value> = element["unmodeledStyle"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| entry["cssProperty"] == "overflow-anchor")
        .collect();
    assert_eq!(entries.len(), 1, "{element}");
    assert_eq!(entries[0]["affectsLayout"], false, "{entries:?}");

    // `border-spacing` is a modeled property now, so both winners cascade into
    // the typed `borderSpacing` pair with no unmodeled residue. The zero initial
    // value and the non-table leaf cannot change table geometry, so both reads
    // stay proven.
    for (class, spacing, width) in [("spacing-zero", 0.0, "43"), ("spacing-leaf", 2.0, "44")] {
        let element = find_element_by_class(&root, class).expect(class);
        assert_eq!(element["props"]["data-width"]["value"], width, "{element}");
        let unmodeled: Vec<&Value> = element["unmodeledStyle"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|entry| entry["cssProperty"] == "border-spacing")
            .collect();
        assert!(unmodeled.is_empty(), "{element}");
        let modeled: Vec<&Value> = element["style"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|entry| entry["property"] == "borderSpacing")
            .collect();
        assert_eq!(modeled.len(), 1, "{element}");
        for axis in ["horizontal", "vertical"] {
            let dimension = &modeled[0]["value"][axis];
            assert_eq!(
                dimension["kind"],
                serde_json::json!("dimension"),
                "{class} {axis}: {element}"
            );
            assert_eq!(
                dimension["unit"],
                serde_json::json!("px"),
                "{class} {axis}: {element}"
            );
            assert_eq!(
                dimension["value"].as_f64(),
                Some(spacing),
                "{class} {axis}: {element}"
            );
        }
    }

    // `text-indent` is a modeled property now, so the literal zero winner never
    // reaches the unmodeled discharge path: it cascades into the `textIndent`
    // model property with no unmodeled residue, and the layout engine itself
    // applies the zero indent. The read still answers because the box geometry
    // is explicit.
    let indent = find_element_by_class(&root, "indent").expect("indent");
    assert_eq!(indent["props"]["data-width"]["value"], "42", "{indent}");
    let unmodeled_indent: Vec<&Value> = indent["unmodeledStyle"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| entry["cssProperty"] == "text-indent")
        .collect();
    assert!(unmodeled_indent.is_empty(), "{indent}");
    let modeled_indent: Vec<&Value> = indent["style"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| entry["property"] == "textIndent")
        .collect();
    assert_eq!(modeled_indent.len(), 1, "{indent}");
    assert_eq!(
        modeled_indent[0]["value"],
        serde_json::json!({"kind": "length", "unit": "px", "value": 0}),
        "{indent}"
    );
}

/// Paint-only and interaction-only undecided evidence stays visible too. Neither
/// can change the geometry measured by the bridge.
#[test]
fn undecided_inert_unmodeled_evidence_stays_visible_without_blocking_layout_reads() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = '@supports (scrollbar-color: red transparent){*{scrollbar-color:red transparent;cursor:wait}} .probe{width:40px;height:10px}';
document.head.appendChild(sheet);
const probe = document.createElement('main');
probe.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
probe.className = 'probe';
document.body.appendChild(probe);
const width = probe.offsetWidth;
if (Number.isFinite(width)) probe.setAttribute('data-width', String(width));
"#,
    );
    let out = directory.path().join("undecided-inert.json");
    let report = directory.path().join("undecided-inert-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let evidence = report_json(&report);
    assert_eq!(
        evidence["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        evidence["measurementReads"]
    );
    assert!(
        response["execution"]["verification"].is_null(),
        "{response}"
    );
    assert_eq!(evidence["measurementReads"]["reads"][0]["status"], "known");

    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let probe = find_element_by_class(&root, "probe").expect("probe");
    // scrollbar-color is modeled as a paint-only property, so its undecided winner is a
    // modeled unresolved value; cursor stays unmodeled evidence. Both stay visible.
    assert!(
        probe["style"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|entry| entry["property"] == "scrollbarColor"
                && entry["value"]["kind"] == "unresolved"
                && entry["value"]["reason"]
                    .as_str()
                    .is_some_and(|reason| reason.contains("@supports"))),
        "scrollbar-color evidence missing from {probe}"
    );
    assert!(
        probe["unresolvedStyle"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|entry| entry["cssProperty"] == "cursor"),
        "cursor evidence missing from {probe}"
    );
}

/// The same undecided cascade evidence still blocks a read when the spec-derived
/// table does not rule out the unmodeled property's layout effect.
#[test]
fn undecided_layout_affecting_unmodeled_evidence_still_blocks_layout_reads() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = '@supports (display: unlisted){.probe{line-break:strict}} .probe{width:40px;height:10px}';
document.head.appendChild(sheet);
const probe = document.createElement('main');
probe.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
probe.className = 'probe';
document.body.appendChild(probe);
const width = probe.offsetWidth;
if (Number.isFinite(width)) probe.setAttribute('data-width', String(width));
"#,
    );
    let out = directory.path().join("undecided-layout.json");
    let report = directory.path().join("undecided-layout-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let evidence = report_json(&report);
    let read = &evidence["measurementReads"]["reads"][0];
    assert_eq!(read["api"], "offsetWidth");
    assert_eq!(read["status"], "unknown", "{read}");
    assert_eq!(
        response["execution"]["verification"]["reason"], "layout-read-unknown",
        "{response}"
    );

    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let probe = find_element_by_class(&root, "probe").expect("probe");
    assert!(probe["props"]["data-width"].is_null(), "{probe}");
    let entries: Vec<&Value> = probe["style"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| entry["property"] == "lineBreakStrictness")
        .collect();
    assert_eq!(entries.len(), 1, "{probe}");
    assert!(
        entries[0]["value"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("@supports")),
        "{entries:?}"
    );
}

/// Modeled properties that cannot act on an empty box with a fixed width leave its read
/// proven in every form. For a property the layout does not know, values that merely look close to the spec initial value still guard. So do a
/// non-initial inherited value on an ancestor and every CSS-wide or substituted form.
#[test]
fn non_initial_substituted_and_inherited_values_keep_layout_guards() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = [
  '.autospace{width:50px;height:10px;text-autospace:punctuation}',
  '.spacing-var{width:51px;height:10px;--amount:0px;border-spacing:var(--amount)}',
  '.indent-inherit{width:52px;height:10px;text-indent:inherit}',
  '.indent-unset{width:53px;height:10px;text-indent:unset}',
  '.indent-revert{width:54px;height:10px;text-indent:revert}',
  '.indent-initial{width:55px;height:10px;text-indent:initial}',
  '.spacing-table{display:table;width:56px;height:10px;border-spacing:2px}',
  '.spacing-parent{display:block;border-spacing:2px}',
  '.spacing-parent .child{display:table;width:57px;height:10px}',
  '.modify{width:58px;height:10px;-webkit-user-modify:read-write}',
  '.modify-var{width:59px;height:10px;--mode:read-only;-webkit-user-modify:var(--mode)}',
  '.modify-inherit{width:60px;height:10px;-webkit-user-modify:inherit}',
  '.modify-unset{width:61px;height:10px;-webkit-user-modify:unset}',
  '.modify-revert{width:62px;height:10px;-webkit-user-modify:revert}'
].join('');
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
document.body.appendChild(root);
const reads = [];
for (const className of [
  'spacing-var',
  'indent-inherit',
  'indent-unset',
  'indent-revert',
  'indent-initial',
  'spacing-table'
]) {
  const probe = document.createElement('div');
  probe.className = className;
  root.appendChild(probe);
  reads.push(probe);
}
const parent = document.createElement('div');
parent.className = 'spacing-parent';
const child = document.createElement('div');
child.className = 'child';
parent.appendChild(child);
root.appendChild(parent);
reads.push(child);
for (const className of [
  'modify',
  'modify-var',
  'modify-inherit',
  'modify-unset',
  'modify-revert',
  'autospace'
]) {
  const probe = document.createElement('div');
  probe.className = className;
  root.appendChild(probe);
  reads.push(probe);
}
for (const probe of reads) void probe.offsetWidth;
"#,
    );
    let out = directory.path().join("still-guarded.json");
    let report = directory.path().join("still-guarded-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let evidence = report_json(&report);
    let reads = evidence["measurementReads"]["reads"]
        .as_array()
        .expect("measurement reads");
    assert_eq!(reads.len(), 13, "{reads:?}");
    // The layout does not separate punctuation, so it guards as an unknown property does.
    let (modeled, guarded) = reads.split_at(7);
    for (read, answer) in modeled.iter().zip(51..) {
        assert_eq!(read["api"], "offsetWidth");
        assert_eq!(read["status"], "known", "{read}");
        assert_eq!(read["answer"].as_f64(), Some(f64::from(answer)), "{read}");
    }
    for read in guarded {
        assert_eq!(read["api"], "offsetWidth");
        assert_eq!(read["status"], "unknown", "{read}");
    }
    assert_eq!(
        response["execution"]["verification"]["reason"], "layout-read-unknown",
        "{response}"
    );

    // `border-spacing` is a modeled property now: the substituted winner cascades
    // into the typed `borderSpacing` pair instead of unmodeled evidence. The
    // provenance text still names the var() reference, and the substitution
    // types the zero length on both axes.
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let substituted = find_element_by_class(&root, "spacing-var").expect("spacing-var");
    let entries: Vec<&Value> = substituted["style"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| entry["property"] == "borderSpacing")
        .collect();
    assert_eq!(entries.len(), 1, "{substituted}");
    assert!(
        entries[0]["from"]["text"]
            .as_str()
            .is_some_and(|text| text.contains("var(--amount")),
        "{entries:?}"
    );
    for axis in ["horizontal", "vertical"] {
        let dimension = &entries[0]["value"][axis];
        assert_eq!(
            dimension["kind"],
            serde_json::json!("dimension"),
            "{axis}: {entries:?}"
        );
        assert_eq!(
            dimension["unit"],
            serde_json::json!("px"),
            "{axis}: {entries:?}"
        );
        assert_eq!(
            dimension["value"].as_f64(),
            Some(0.0),
            "{axis}: {entries:?}"
        );
    }
}

/// Dependency-scoped taint: a later in-flow block sibling cannot move an earlier block.
/// The list and overflow-wrap declarations before the probe are independently proven
/// inapplicable here (`list-style:none` creates no marker, and every measured word fits).
#[test]
fn later_block_unknown_and_proven_inapplicable_properties_do_not_taint_earlier_reads() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = 'ul { list-style: none; margin: 0; padding: 0; } a { overflow-wrap: break-word; } .probe { width: 20px; height: 6px; } .unknown { width: 30px; height: 8px; content-visibility: auto; }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const list = document.createElement('ul');
const item = document.createElement('li');
const link = document.createElement('a');
link.href = '#';
link.textContent = 'short link';
item.appendChild(link);
list.appendChild(item);
const probe = document.createElement('div');
probe.className = 'probe';
const unknown = document.createElement('div');
unknown.className = 'unknown';
root.append(list, probe, unknown);
document.body.appendChild(root);
const top = probe.getBoundingClientRect().top;
if (top === top) probe.setAttribute('data-top', String(top));
"#,
    );
    let out = directory.path().join("dependency-scoped.json");
    let report = directory.path().join("dependency-scoped-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let report = report_json(&report);
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    assert!(
        response["execution"]["verification"].is_null(),
        "{response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let probe = find_element_by_class(&root, "probe").expect("probe");
    assert!(
        probe["props"]["data-top"]["value"].as_str().is_some(),
        "{probe}"
    );
}

#[test]
fn box_resets_preserve_physical_spacing_and_paint_uncertainty() {
    let directory = tempfile::tempdir().expect("fixture");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = 'html,body{margin:0;padding:0} main{box-sizing:border-box;margin-left:13px;max-width:75px;padding-left:15px;width:150px;height:44px} main{box-sizing:initial;max-width:unset;accent-color:red;text-shadow:1px 1px 1px red}';
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
root.className = 'host';
document.body.appendChild(root);
const box = root.getBoundingClientRect();
root.dataset.probe = [box.x,box.y,box.width,box.height,root.offsetWidth].join(',');
"#,
    );
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let host = find_element_by_class(&root, "host").expect("host");
    assert_eq!(host["props"]["data-probe"]["value"], "13,0,165,44,165");
    let typed = host["style"].as_array().expect("paint evidence");
    assert!(typed.iter().any(|s| s["property"] == "accentColor"));
    assert!(
        !host["unmodeledStyle"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|s| s["cssProperty"] == "text-shadow")
    );
    let shadow = host["style"]
        .as_array()
        .expect("style")
        .iter()
        .find(|declaration| declaration["property"] == "textShadow")
        .expect("typed shadow");
    assert_eq!(
        shadow["value"],
        serde_json::json!({"kind":"textShadows", "layers":[{
            "x":{"value":1,"unit":"px"},"y":{"value":1,"unit":"px"},
            "blur":{"value":1,"unit":"px"},"color":"#ff0000"
        }]})
    );
}

#[test]
fn spec_inert_container_name_and_quotes_do_not_block_layout_reads() {
    for (css, extra_js) in [
        (".probe{container-name:panel;width:20px;height:10px}", ""),
        (
            ".probe{container-type:inline-size;container-name:panel;width:20px;height:10px}@container other (width > 0px){.missing{width:1px}}",
            "",
        ),
        (
            ".probe{container-type:inline-size;container-name:panel;width:20px;height:10px}@container (width > 0px){.missing{width:1px}}",
            "",
        ),
        (".probe{quotes:'“' '”';width:20px;height:10px}", ""),
        (
            ".probe{quotes:'“' '”';width:20px;height:10px}.probe::before{content:'open-quote'}",
            "",
        ),
        (
            ".probe{quotes:'“' '”';width:20px;height:10px}.probe::before{content:contents}",
            "",
        ),
        (
            ".probe{quotes:'“' '”';width:20px;height:10px}.probe p:first-of-type::before{content:open-quote}",
            "",
        ),
        (
            ".probe{quotes:'“' '”';width:20px;height:10px}.probe::before{content:open-quote}.probe.off::before{content:none}",
            "probe.classList.add('off');",
        ),
    ] {
        let (_directory, _response, report) = execute_probe_fixture(css, extra_js);
        assert_eq!(
            report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
            "{css}: {}",
            report["measurementReads"]
        );
        assert_eq!(
            report["measurementReads"]["reads"][0]["status"], "known",
            "{css}: {}",
            report["measurementReads"]
        );
    }
}

#[test]
fn user_agent_q_quotes_are_overridable_negative_evidence() {
    for (css, known) in [
        (".probe{quotes:'«' '»';width:20px;height:10px}", false),
        (
            ".probe{quotes:'«' '»';width:20px;height:10px}.probe::before,.probe::after{content:none}",
            true,
        ),
        (
            ".probe{quotes:'«' '»';width:20px;height:10px}.probe::before,.probe::after{content:'x'}",
            true,
        ),
    ] {
        let (_directory, _response, report) = execute_probe_element_fixture("q", css, "");
        assert_eq!(
            report["measurementReads"]["nonFiniteAnswers"]["count"] == 0,
            known,
            "{css}: {}",
            report["measurementReads"]
        );
    }
}

#[test]
fn quote_content_outside_the_quotes_subtree_does_not_block_layout_reads() {
    // `quotes` is inherited, so quote generation in a sibling subtree cannot be
    // selected by this element's value (CSS Generated Content 3 §3.2 and §4).
    let directory = tempfile::tempdir().expect("fixture");
    write_fixture(
        directory.path(),
        r#"
const style=document.createElement('style');
style.textContent='.probe{quotes:"“" "”";width:20px;height:10px}.host blockquote p:first-of-type::before{content:open-quote}';
document.head.appendChild(style);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const probe=document.createElement('div');
probe.className='probe';
probe.textContent='measured';
const host=document.createElement('div');
host.className='host';
const quote=document.createElement('blockquote');
const child=document.createElement('p');
child.textContent='inner';
quote.appendChild(child);
host.appendChild(quote);
root.appendChild(probe);
root.appendChild(host);
document.body.appendChild(root);
probe.dataset.measured=String(probe.getBoundingClientRect().width);
"#,
    );
    let out = directory.path().join("out.json");
    let report = directory.path().join("report.json");
    let (result, err) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(result["execution"]["status"], "executed", "{err}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let probe = find_element_by_class(&root, "probe").expect("probe");
    assert_eq!(
        probe["props"]["data-measured"]["value"],
        "20",
        "reads={}",
        report_json(&report)["measurementReads"]
    );
}

#[test]
fn quote_keyword_content_keeps_quotes_layout_unknown() {
    for (css, extra_js) in [
        (
            ".probe{quotes:'“' '”';width:20px;height:10px}.probe::before{content:open-quote}",
            "",
        ),
        (
            ".probe{quotes:'“' '”';width:20px;height:10px}.probe::after{content:'x' no-open-quote}",
            "",
        ),
        (
            ".probe{quotes:'“' '”';width:20px;height:10px}.probe p:first-of-type::before{content:close-quote}",
            "const child = document.createElement('p'); child.textContent = 'inner'; probe.appendChild(child);",
        ),
    ] {
        let (_directory, _response, report) = execute_probe_fixture(css, extra_js);
        assert_eq!(
            report["measurementReads"]["nonFiniteAnswers"]["count"], 1,
            "{css}: {}",
            report["measurementReads"]
        );
        assert!(
            final_layout_evidence(&report).contains("unmodeled property quotes may affect layout"),
            "{css}: {}",
            final_layout_evidence(&report)
        );
    }
}

#[test]
fn named_container_query_use_stays_unknown_through_the_query_rule_not_the_name() {
    // CSS Containment 3 §4.1 gives container-name no layout effect of its own. The
    // shrink-to-fit container inline size remains unproven, and that uncertainty is
    // represented by the layout-affecting query rule it can select.
    let (_directory, _response, report) = execute_probe_fixture(
        ".probe{display:inline-block;container-type:inline-size;container-name:panel;height:10px}@container panel (width > 0px){.inner{width:1px}}",
        "const inner = document.createElement('span'); inner.className = 'inner'; inner.textContent = 'x'; probe.appendChild(inner);",
    );
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 1,
        "{}",
        report["measurementReads"]
    );
    let evidence = final_layout_evidence(&report);
    assert!(
        evidence
            .contains("width: query container content-box inline size is not compile-time proven"),
        "{evidence}"
    );
    assert!(
        !evidence.contains("unmodeled property container-name may affect layout"),
        "{evidence}"
    );
}

/// A winning `container` shorthand carries the same names as its `container-name`
/// longhand (CSS Containment 3 §4.3). When none of those names select a query, the
/// shorthand form must not become a name blocker merely because its longhand winner
/// keeps the shorthand source text. `size` containment itself remains honestly unknown.
#[test]
fn unmatched_container_query_name_in_container_shorthand_does_not_block_layout_reads() {
    let (_directory, _response, report) = execute_probe_fixture(
        ".probe{container:panel/size;width:20px;height:10px}@container other (width > 0px){.inner{width:1px}}",
        "const inner = document.createElement('span'); inner.className = 'inner'; inner.textContent = 'x'; probe.appendChild(inner);",
    );
    let evidence = final_layout_evidence(&report);
    assert!(
        !evidence.contains("unmodeled property container-name may affect layout"),
        "{evidence}"
    );
}

/// The same used name on a decided query container is inert evidence: the container
/// fixed point already accounts for every rule the name can select.
#[test]
fn named_container_query_on_a_decided_container_does_not_block_layout_reads() {
    let (_directory, _response, report) = execute_probe_fixture(
        ".probe{container-type:inline-size;container-name:panel;width:20px;height:10px}@container panel (width > 0px){.missing{width:1px}}",
        "",
    );
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
}

#[test]
fn mask_layers_preserve_paint_evidence_without_blocking_scroll_measurements() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = '.pane{width:60px;height:30px;overflow:scroll;mask-image:linear-gradient(black,transparent);mask-repeat:no-repeat;mask-composite:intersect;-webkit-mask-image:linear-gradient(black,transparent);-webkit-mask-composite:source-in;-webkit-mask-repeat:no-repeat}.inner{width:100px;height:90px}';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const pane = document.createElement('div');
pane.className = 'pane';
const inner = document.createElement('div');
inner.className = 'inner';
pane.appendChild(inner);
root.appendChild(pane);
document.body.appendChild(root);
root.dataset.measured = [pane.clientHeight,pane.scrollHeight,pane.getBoundingClientRect().width].join(',');
"#,
    );
    let out = directory.path().join("model.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let main = find_element_by_tag(&root, "main").expect("main");
    assert_eq!(
        main["props"]["data-measured"]["value"],
        "30,90,60",
        "{}",
        report_json(&report)["measurementReads"]
    );
    let pane = find_element_by_class(&root, "pane").expect("pane");
    // Prefixed and standard mask longhands compose into one typed mask layer list.
    let mask = pane["style"]
        .as_array()
        .and_then(|style| style.iter().find(|d| d["property"] == "maskLayers"))
        .expect("maskLayers");
    let layer = &mask["value"]["layers"][0];
    assert_eq!(layer["paint"]["kind"], "linearGradient", "{mask}");
    assert_eq!(layer["composite"], "intersect", "{mask}");
    assert_eq!(layer["repeat"]["x"], "noRepeat", "{mask}");
    assert!(
        pane["unmodeledStyle"]
            .as_array()
            .is_none_or(|items| items.iter().all(|s| !s["cssProperty"]
                .as_str()
                .unwrap_or_default()
                .contains("mask"))),
        "{}",
        pane["unmodeledStyle"]
    );
}

#[test]
fn retired_defaults_and_shorthand_resets_keep_sizes_known() {
    let samples = include_str!("../../../../fixtures/compiled-styles/retired.jsonl")
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("retired sample"))
        .collect::<Vec<_>>();
    let probe = |declarations: &str, inert: bool| {
        let css = format!(".probe{{width:40px;height:10px;{declarations}}}");
        let (dir, _, report) = execute_probe_fixture(&css, "");
        if inert {
            let reads = &report["measurementReads"];
            assert_eq!(reads["nonFiniteAnswers"]["count"], 0, "{css}: {reads}");
            assert_eq!(reads["reads"][0]["status"], "known", "{css}: {reads}");
        }
        let root = expanded_root(
            &dir.path().join("expanded.json"),
            "src/routes/login.tsx#LoginCard",
        );
        let element = find_element_by_class(&root, "probe").expect("probe");
        element["unmodeledStyle"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|entry| entry["cssProperty"].as_str())
            .filter(|name| dui_css::retired::is_retired(name))
            .map(str::to_owned)
            .collect::<std::collections::BTreeSet<_>>()
    };
    let mut initial = String::new();
    let mut other = String::new();
    let mut expected = std::collections::BTreeSet::new();
    for sample in samples {
        let name = sample["property"].as_str().expect("property");
        let value = sample["value"].as_str().expect("value");
        let default = dui_css::property_values::initial_value_text(name).expect("initial");
        initial.push_str(&format!("{name}:{default};"));
        other.push_str(&format!("{name}:{value};"));
        expected.insert(name.to_owned());
    }
    assert!(probe(&initial, true).is_empty());
    assert_eq!(probe(&other, false), expected);
    assert!(probe("font:16px Arial", true).is_empty());
    // The packaged face does not prove changes to synthesis of weight, style or
    // position. Small caps alone is modeled by layout.
    for (declaration, switch, caps, known) in [
        ("font-synthesis:none", "none", "none", false),
        (
            "font-synthesis:weight style small-caps position",
            "auto",
            "auto",
            true,
        ),
        ("font-synthesis:weight style position", "auto", "none", true),
    ] {
        let css = format!(".probe{{width:40px;height:10px;{declaration}}}");
        let (dir, response, report) = execute_probe_fixture(&css, "");
        let reads = &report["measurementReads"];
        assert_eq!(reads["count"], 1, "{css}: {reads}");
        let read = &reads["reads"][0];
        assert_eq!(read["api"], "getBoundingClientRect", "{css}: {reads}");
        let root = expanded_root(
            &dir.path().join("expanded.json"),
            "src/routes/login.tsx#LoginCard",
        );
        let el = find_element_by_class(&root, "probe").expect("probe");
        if known {
            assert_eq!(read["status"], "known", "{css}: {reads}");
            assert_eq!(reads["nonFiniteAnswers"]["count"], 0, "{css}: {reads}");
            assert_eq!(
                read["answer"]["width"].as_f64(),
                Some(40.0),
                "{css}: {read}"
            );
            assert_eq!(
                read["answer"]["height"].as_f64(),
                Some(10.0),
                "{css}: {read}"
            );
        } else {
            assert_eq!(read["status"], "unknown", "{css}: {reads}");
            assert_eq!(reads["nonFiniteAnswers"]["count"], 1, "{css}: {reads}");
            assert_eq!(
                response["execution"]["verification"]["reason"], "layout-read-unknown",
                "{css}: {response}"
            );
            assert!(read["answer"].is_null(), "{css}: {read}");
        }
        for (name, expected) in [
            ("fontSynthesisWeight", switch),
            ("fontSynthesisStyle", switch),
            ("fontSynthesisSmallCaps", caps),
            ("fontSynthesisPosition", switch),
        ] {
            let values: Vec<_> = el["style"]
                .as_array()
                .expect("style")
                .iter()
                .filter(|s| s["property"] == name)
                .map(|s| &s["value"])
                .collect();
            assert_eq!(
                values,
                [&serde_json::json!({"kind":"keyword","value":expected})],
                "{css}: {name}"
            );
        }
        for key in ["unresolvedStyle", "unmodeledStyle"] {
            assert!(
                !el[key]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|e| e["cssProperty"]
                        .as_str()
                        .is_some_and(|name| name.starts_with("font-synthesis"))),
                "{css}: {}",
                el[key]
            );
        }
    }
}
