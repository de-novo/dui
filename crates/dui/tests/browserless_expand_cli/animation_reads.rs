//! Reads of boxes with animations.

use crate::document_fixture::{run_document_app_expand, write_document_app_fixture};
use crate::expanded::{
    expanded_model, expanded_root, find_element_by_class, find_element_by_tag, report_json,
};
use crate::fixture::{run_execute_at_time, run_execute_with_report, write_fixture};
use serde_json::Value;
use std::path::Path;

#[test]
fn animation_geometry_requires_known_paint_only_keyframes() {
    for inline in [false, true] {
        for (animation, frames, known) in [
            (
                "pulse 2s infinite",
                "@keyframes pulse{0%{box-shadow:0 0 red}to{box-shadow:0 0 5px blue}}",
                true,
            ),
            ("pulse 2s", "@keyframes pulse{to{opacity:.5}}", true),
            (
                "pulse 2s, move 1s",
                "@keyframes pulse{to{color:red}} @keyframes move{to{margin-left:3px}}",
                false,
            ),
            (
                "pulse 2s",
                "@keyframes pulse{to{transform:scale(2)}}",
                false,
            ),
            ("pulse 2s", "@keyframes pulse{to{filter:blur(2px)}}", true),
            (
                "pulse 2s",
                "@keyframes pulse{to{mix-blend-mode:screen;isolation:isolate;background:linear-gradient(red,blue) center/50% 50% no-repeat fixed;background-position-x:1px;background-position-y:2px;stroke-dasharray:1px 2px;stroke-dashoffset:1px;stroke-linecap:round;stroke-linejoin:round;stroke-miterlimit:2}}",
                true,
            ),
            (
                "pulse 2s",
                "@keyframes pulse{to{opacity:.5}} @media (min-width:1px){@keyframes pulse{to{height:40px}}}",
                false,
            ),
            ("pulse 2s", "@keyframes pulse{to{--distance:80px}}", false),
            // CSS Animations 1 §4.1: no matching keyframes rule means the animation
            // does not execute, so a complete cascade has nothing to guard.
            ("pulse 2s", "", true),
        ] {
            let declaration = format!("animation:{animation};");
            let (sheet_rule, inline_rule) = if inline {
                ("", declaration.as_str())
            } else {
                (declaration.as_str(), "")
            };
            let directory = tempfile::tempdir().expect("fixture");
            write_fixture(
                directory.path(),
                &format!(
                    r#"
const style=document.createElement('style');
style.textContent='.row{{width:73px;height:10px;{sheet_rule}}} {frames}';
document.head.appendChild(style);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const row=document.createElement('div');
row.className='row';
if ('{inline_rule}') row.setAttribute('style','{inline_rule}');
root.appendChild(row);
document.body.appendChild(root);
root.dataset.measured=String(row.getBoundingClientRect().width);
"#
                ),
            );
            let out = directory.path().join("out.json");
            let report = directory.path().join("report.json");
            let (result, err) = run_execute_with_report(directory.path(), &out, &report);
            assert_eq!(result["execution"]["status"], "executed", "{err}");
            let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
            let main = find_element_by_tag(&root, "main").expect("main");
            let row = find_element_by_class(&root, "row").expect("row");
            assert_eq!(
                main["props"]["data-measured"]["value"],
                if known { "73" } else { "NaN" },
                "inline={inline} {animation} {frames} {} {} {}",
                report_json(&report)["measurementReads"],
                row["unmodeledStyle"],
                row["unresolvedStyle"]
            );
        }
    }
}

#[test]
fn substituted_animation_name_allows_paint_only_keyframes() {
    for (custom, animation, expected) in [
        ("--rise:fade 200ms ease-out both", "var(--rise)", "73"),
        ("--rise:fade 200ms ease-out both", "var(--missing)", "NaN"),
    ] {
        let directory = tempfile::tempdir().expect("fixture");
        write_fixture(
            directory.path(),
            &format!(
                r#"
const style=document.createElement('style');
style.textContent='.row{{width:73px;height:10px;{custom};animation:{animation};}} @keyframes fade{{to{{opacity:.5;color:red}}}}';
document.head.appendChild(style);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const row=document.createElement('div');
row.className='row';
root.appendChild(row);
document.body.appendChild(root);
root.dataset.measured=String(row.getBoundingClientRect().width);
"#
            ),
        );
        let out = directory.path().join("out.json");
        let report = directory.path().join("report.json");
        let (result, err) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(result["execution"]["status"], "executed", "{err}");
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let main = find_element_by_tag(&root, "main").expect("main");
        let row = find_element_by_class(&root, "row").expect("row");
        assert_eq!(
            main["props"]["data-measured"]["value"],
            expected,
            "{custom} {animation}: {} {}",
            report_json(&report)["measurementReads"],
            row["unmodeledStyle"]
        );
        if expected == "73" {
            assert!(
                row["unmodeledStyle"].as_array().is_some_and(|styles| {
                    styles.iter().any(|style| {
                        style["cssProperty"] == "animation"
                            && style["substitutedValue"] == "fade 200ms ease-out both"
                    })
                }),
                "substituted animation winner: {}",
                row["unmodeledStyle"]
            );
        }
    }
}

/// Offset widths of an animated row and its sibling, for animation declarations whose
/// effects the scoping must bound without the broad layout guard. `offsetWidth` is a
/// layout metric: transform keyframes never change it, layout keyframes always can.
#[test]
fn animation_competition_and_missing_keyframes_scope_by_spec_rules() {
    for (css, expected) in [
        // The shorthand resets every lane at its own cascade position and the longhand
        // restates the same name, so either ordering animates transform keyframes only.
        (
            ".row{width:73px;height:10px;animation:spin 1s infinite;animation-name:spin} .after{width:29px;height:10px} @keyframes spin{to{transform:rotate(360deg)}}",
            "73,29",
        ),
        // A timing-only override agrees on the keyframes under every ordering.
        (
            ".row{width:73px;height:10px;animation:spin 1s infinite;animation-duration:2s} .after{width:29px;height:10px} @keyframes spin{to{transform:rotate(360deg)}}",
            "73,29",
        ),
        // The name override disagrees across orderings and one side animates width.
        (
            ".row{width:73px;height:10px;animation:spin 1s infinite;animation-name:grow} .after{width:29px;height:10px} @keyframes spin{to{transform:rotate(360deg)}} @keyframes grow{to{width:150px}}",
            "NaN,NaN",
        ),
        // The timing-function lane never changes which properties keyframes can reach.
        (
            ".row{width:73px;height:10px;animation:spin 1s infinite;animation-timing-function:ease-in} .after{width:29px;height:10px} @keyframes spin{to{transform:rotate(360deg)}}",
            "73,29",
        ),
        // Vendor-prefixed aliases of one declaration are the same animation either way.
        (
            ".row{width:73px;height:10px;-webkit-animation:spin 1s infinite;animation:spin 1s infinite} .after{width:29px;height:10px} @keyframes spin{to{transform:rotate(360deg)}}",
            "73,29",
        ),
        // Distinct prefixed values cannot be ordered locally, and one animates width.
        (
            ".row{width:73px;height:10px;-webkit-animation:spin 1s infinite;animation:grow 1s infinite} .after{width:29px;height:10px} @keyframes spin{to{transform:rotate(360deg)}} @keyframes grow{to{width:150px}}",
            "NaN,NaN",
        ),
    ] {
        let directory = tempfile::tempdir().expect("fixture");
        write_fixture(
            directory.path(),
            &format!(
                r#"
const style=document.createElement('style');
style.textContent='{}';
document.head.appendChild(style);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const row=document.createElement('div');
row.className='row';
const after=document.createElement('div');
after.className='after';
root.appendChild(row);
root.appendChild(after);
document.body.appendChild(root);
root.dataset.measured=[row.offsetWidth,after.offsetWidth].join(',');
"#,
                css
            ),
        );
        let out = directory.path().join("out.json");
        let report = directory.path().join("report.json");
        let (result, err) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(result["execution"]["status"], "executed", "{err}");
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let main = find_element_by_tag(&root, "main").expect("main");
        let row = find_element_by_class(&root, "row").expect("row");
        assert_eq!(
            main["props"]["data-measured"]["value"],
            expected,
            "{css}: {} {}",
            report_json(&report)["measurementReads"],
            row["unmodeledStyle"]
        );
    }
}

fn write_transform_animation_fixture(animation: &str) -> (tempfile::TempDir, Value, Value, String) {
    let directory = tempfile::tempdir().expect("fixture");
    write_fixture(
        directory.path(),
        &format!(
            r#"
const style=document.createElement('style');
style.textContent='.pane{{overflow:auto;width:100px;height:80px;}} .row{{width:73px;height:10px;animation:{animation};}} .after{{width:29px;height:10px;}} @keyframes move{{to{{transform:translateX(12px)}}}}';
document.head.appendChild(style);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const pane=document.createElement('div');
pane.className='pane';
const row=document.createElement('div');
row.className='row';
const after=document.createElement('div');
after.className='after';
pane.appendChild(row);
pane.appendChild(after);
root.appendChild(pane);
document.body.appendChild(root);
const rect=row.getBoundingClientRect();
root.dataset.measured=[after.getBoundingClientRect().width,rect.width,row.offsetWidth,row.clientWidth,pane.scrollWidth].join(',');
"#
        ),
    );
    let out = directory.path().join("out.json");
    let report = directory.path().join("report.json");
    let (result, err) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(result["execution"]["status"], "executed", "{err}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    (directory, root, report_json(&report), err)
}

#[test]
fn transform_animation_scopes_rects_scroll_sizes_and_untransformed_metrics() {
    for animation in ["move 2s", "move 200ms forwards", "move 1s infinite"] {
        let (_directory, root, report, _) = write_transform_animation_fixture(animation);
        let main = find_element_by_tag(&root, "main").expect("main");
        assert_eq!(
            main["props"]["data-measured"]["value"], "29,NaN,73,73,NaN",
            "{animation}: {}",
            report["measurementReads"]
        );
    }
}

#[test]
fn paused_transform_animation_is_not_finished() {
    let (_directory, root, report, _) = write_transform_animation_fixture("move 200ms paused");
    let main = find_element_by_tag(&root, "main").expect("main");
    assert_eq!(
        main["props"]["data-measured"]["value"], "29,NaN,73,73,NaN",
        "{}",
        report["measurementReads"]
    );
}

#[test]
fn absent_user_agent_autofill_does_not_extend_a_finished_animation() {
    // HTML §4.16.3 ties `:autofill` and `:-webkit-autofill` to input values filled
    // by the user agent. The deterministic browserless runtime has no autofill store,
    // so the long autofill-only duration must not join the animation evidence. The
    // unfinished control keeps the layout guard even after the same proof is sound.
    for (duration, expected) in [("10ms", "73"), ("1000000s", "NaN")] {
        let directory = tempfile::tempdir().expect("fixture");
        write_fixture(
            directory.path(),
            &format!(
                r#"
const style=document.createElement('style');
style.textContent='.row{{width:73px;height:10px;padding:0;border:0;appearance:none;animation:cancel {duration};}} .row:-webkit-autofill{{animation:fill 5000s;}} @keyframes cancel{{from{{display:block}}}} @keyframes fill{{from{{display:block}}}}';
document.head.appendChild(style);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const row=document.createElement('input');
row.className='row';
root.appendChild(row);
document.body.appendChild(root);
root.dataset.measured=String(row.getBoundingClientRect().width);
"#
            ),
        );
        let out = directory.path().join("out.json");
        let report = directory.path().join("report.json");
        let (result, err) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(result["execution"]["status"], "executed", "{err}");
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let main = find_element_by_tag(&root, "main").expect("main");
        assert_eq!(
            main["props"]["data-measured"]["value"],
            expected,
            "{duration}: reads={} row={}",
            report_json(&report)["measurementReads"],
            find_element_by_class(&root, "row").expect("row")["unmodeledStyle"]
        );
    }
}

#[test]
fn finished_fill_none_layout_animation_has_no_effect() {
    let directory = tempfile::tempdir().expect("fixture");
    write_fixture(
        directory.path(),
        r#"
const style=document.createElement('style');
style.textContent='.row{width:73px;height:10px;animation:grow 200ms;} .after{width:29px;height:10px;} @keyframes grow{from{width:1px}to{width:150px}}';
document.head.appendChild(style);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const row=document.createElement('div');
row.className='row';
const after=document.createElement('div');
after.className='after';
root.appendChild(row);
root.appendChild(after);
document.body.appendChild(root);
root.dataset.measured=[row.getBoundingClientRect().width,after.getBoundingClientRect().width].join(',');
"#,
    );
    let out = directory.path().join("out.json");
    let report = directory.path().join("report.json");
    let (result, err) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(result["execution"]["status"], "executed", "{err}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let main = find_element_by_tag(&root, "main").expect("main");
    assert_eq!(
        main["props"]["data-measured"]["value"],
        "73,29",
        "reads={} timeStates={} row={}",
        report_json(&report)["measurementReads"],
        report_json(&report)["timeStates"],
        find_element_by_class(&root, "row").expect("row")["unmodeledStyle"]
    );
}

#[test]
fn finished_longhand_layout_animation_has_no_effect() {
    let directory = tempfile::tempdir().expect("fixture");
    write_fixture(
        directory.path(),
        r#"
const style=document.createElement('style');
style.textContent='.row{width:73px;height:10px;animation-name:grow;animation-duration:200ms;} .after{width:29px;height:10px;} @keyframes grow{from{width:1px}to{width:150px}}';
document.head.appendChild(style);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const row=document.createElement('div');
row.className='row';
const after=document.createElement('div');
after.className='after';
root.appendChild(row);
root.appendChild(after);
document.body.appendChild(root);
root.dataset.measured=[row.getBoundingClientRect().width,after.getBoundingClientRect().width].join(',');
"#,
    );
    let out = directory.path().join("out.json");
    let report = directory.path().join("report.json");
    let (result, err) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(result["execution"]["status"], "executed", "{err}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let main = find_element_by_tag(&root, "main").expect("main");
    assert_eq!(
        main["props"]["data-measured"]["value"],
        "73,29",
        "{}",
        report_json(&report)["measurementReads"]
    );
}

#[test]
fn competing_longhand_timing_keeps_the_layout_guard() {
    let directory = tempfile::tempdir().expect("fixture");
    write_fixture(
        directory.path(),
        r#"
const style=document.createElement('style');
style.textContent='.row{width:73px;height:10px;animation:grow 200ms;} .slower{animation-duration:1000000s;} @keyframes grow{from{width:1px}to{width:150px}}';
document.head.appendChild(style);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const row=document.createElement('div');
row.className='row slower';
root.appendChild(row);
document.body.appendChild(root);
root.dataset.measured=String(row.getBoundingClientRect().width);
"#,
    );
    let out = directory.path().join("out.json");
    let report = directory.path().join("report.json");
    let (result, err) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(result["execution"]["status"], "executed", "{err}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let main = find_element_by_tag(&root, "main").expect("main");
    assert_eq!(
        main["props"]["data-measured"]["value"],
        "NaN",
        "{}",
        report_json(&report)["measurementReads"]
    );
}

#[test]
fn animation_finishedness_is_bounded_by_the_mutation_quiet_window() {
    // The element is inserted by a timer at virtual time 400, so its animation starts at
    // 400 and the screen settles at 900. The 400ms animation ends at 800 (before settle)
    // while the 800ms one ends at 1200 (still running at settle) even though both end
    // before the absolute settle clock in delay+time arithmetic that ignores the start.
    for (duration, expected) in [("400ms", "73"), ("800ms", "NaN")] {
        let directory = tempfile::tempdir().expect("fixture");
        write_fixture(
            directory.path(),
            &format!(
                r#"
const style=document.createElement('style');
style.textContent='.row{{width:73px;height:10px;animation:grow {duration};}} @keyframes grow{{from{{width:1px}}to{{width:150px}}}}';
document.head.appendChild(style);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
document.body.appendChild(root);
setTimeout(()=>{{
  const row=document.createElement('div');
  row.className='row';
  root.appendChild(row);
  root.dataset.measured=String(row.getBoundingClientRect().width);
}},400);
"#
            ),
        );
        let out = directory.path().join("out.json");
        let report = directory.path().join("report.json");
        let (result, err) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(result["execution"]["status"], "executed", "{err}");
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let main = find_element_by_tag(&root, "main").expect("main");
        assert_eq!(
            main["props"]["data-measured"]["value"],
            expected,
            "{duration}: reads={} timeStates={}",
            report_json(&report)["measurementReads"],
            report_json(&report)["timeStates"]
        );
    }
}

fn write_animation_clock_fixture(
    root: &Path,
    initial_rule: &str,
    initial_checked: &str,
    write: &str,
) {
    write_fixture(
        root,
        &r#"
const style=document.createElement('style');
style.textContent='input{display:none}.box{width:73px;height:10px;}INITIAL_RULE@keyframes grow{from{width:1px}to{width:150px}}';
document.head.appendChild(style);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const input=document.createElement('input');
input.type='checkbox';
INITIAL_CHECKED
const box=document.createElement('div');
box.className='box';
root.appendChild(input);
root.appendChild(box);
document.body.appendChild(root);
setTimeout(()=>{
WRITE
  void box.getBoundingClientRect().width;
},200);
"#
        .replace("INITIAL_RULE", initial_rule)
        .replace("INITIAL_CHECKED", initial_checked)
        .replace("WRITE", write),
    );
}

fn assert_animation_clock_settles_at(out: &Path, report: &Path, time_ms: u64) {
    let model = expanded_model(out);
    let time = &model["executedDocument"]["time"];
    assert_eq!(time["selection"]["id"], "settle", "{model}");
    assert_eq!(time["selection"]["timeMs"], time_ms, "{model}");
    assert_eq!(time["selection"]["quietMs"], 500, "{model}");
    let report = report_json(report);
    let read = &report["measurementReads"]["reads"][0];
    assert_eq!(read["status"], "known", "{report}");
    assert_eq!(read["answer"]["width"], 73, "{report}");
}

#[test]
fn control_write_moves_the_animation_settle_clock() {
    // The property write at t=200 has no mutation record, but it makes `:checked` match
    // and starts the 400ms width animation. The document is therefore quiet only from
    // t=200, so settle is t=700; at t=500 the same animation would still be running.
    let directory = tempfile::tempdir().expect("fixture");
    write_animation_clock_fixture(
        directory.path(),
        "input:checked~.box{animation:grow 400ms;}",
        "",
        "  input.checked=true;\n",
    );
    let out = directory.path().join("out.json");
    let report = directory.path().join("report.json");
    let (result, err) = run_execute_at_time(directory.path(), &out, &report, "700");
    assert_eq!(result["execution"]["status"], "executed", "{err}");
    assert_animation_clock_settles_at(&out, &report, 700);
}

#[test]
fn cssom_write_moves_the_animation_settle_clock() {
    // The control is already checked in the initial DOM. Inserting the matching rule at
    // t=200 is the write that starts the same animation, so it owns the quiet clock.
    let directory = tempfile::tempdir().expect("fixture");
    write_animation_clock_fixture(
        directory.path(),
        "",
        "input.checked=true;\n",
        "  style.sheet.insertRule('input:checked~.box{animation:grow 400ms;}', style.sheet.cssRules.length);\n",
    );
    let out = directory.path().join("out.json");
    let report = directory.path().join("report.json");
    let (result, err) = run_execute_at_time(directory.path(), &out, &report, "700");
    assert_eq!(result["execution"]["status"], "executed", "{err}");
    assert_animation_clock_settles_at(&out, &report, 700);
}

#[test]
fn unchanged_control_state_does_not_move_the_settle_clock() {
    let directory = tempfile::tempdir().expect("fixture");
    write_animation_clock_fixture(
        directory.path(),
        "input:checked~.box{animation:grow 400ms;}",
        "",
        "",
    );
    let out = directory.path().join("out.json");
    let report = directory.path().join("report.json");
    let (result, err) = run_execute_at_time(directory.path(), &out, &report, "500");
    assert_eq!(result["execution"]["status"], "executed", "{err}");
    assert_animation_clock_settles_at(&out, &report, 500);
}

#[test]
fn active_layout_property_animation_keeps_the_broad_layout_guard() {
    let directory = tempfile::tempdir().expect("fixture");
    write_fixture(
        directory.path(),
        r#"
const style=document.createElement('style');
style.textContent='.row{width:73px;height:10px;animation:grow 2s;} .after{width:29px;height:10px;} @keyframes grow{to{width:150px}}';
document.head.appendChild(style);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const row=document.createElement('div');
row.className='row';
const after=document.createElement('div');
after.className='after';
root.appendChild(row);
root.appendChild(after);
document.body.appendChild(root);
root.dataset.measured=[row.getBoundingClientRect().width,after.getBoundingClientRect().width].join(',');
"#,
    );
    let out = directory.path().join("out.json");
    let report = directory.path().join("report.json");
    let (result, err) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(result["execution"]["status"], "executed", "{err}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let main = find_element_by_tag(&root, "main").expect("main");
    assert_eq!(
        main["props"]["data-measured"]["value"],
        "NaN,NaN",
        "{}",
        report_json(&report)["measurementReads"]
    );
}

#[test]
fn only_an_uncontested_inline_animation_name_reset_allows_geometry() {
    for (inline, rule, expected) in [
        ("transition-duration:0s;animation-name:none;", "", "73"),
        ("animation-name:none;", "animation: none !important;", "73"),
        ("animation-name: grow;", "", "73"),
        (
            "animation-name:none;",
            "animation-name:grow!important;",
            "NaN",
        ),
        (
            "animation-name:none;",
            "animation:grow 1s!important;",
            "NaN",
        ),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(
            directory.path(),
            &format!(
                r#"
const style=document.createElement('style');
style.textContent='@keyframes grow{{to{{width:150px}}}} .row{{width:73px;height:10px;{rule}}}';
document.head.appendChild(style);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const row=document.createElement('div');
row.setAttribute('style','{inline}');
row.className='row';
root.appendChild(row);
document.body.appendChild(root);
root.dataset.measured=String(row.getBoundingClientRect().width);
"#
            ),
        );
        let out = directory.path().join("model.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(response["execution"]["status"], "executed", "{stderr}");
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let main = find_element_by_tag(&root, "main").expect("main");
        assert_eq!(
            main["props"]["data-measured"]["value"],
            expected,
            "{inline} {rule}: {}",
            report_json(&report)["measurementReads"]
        );
    }
}

#[test]
fn animation_cascade_dominance_and_static_inline_reset_unblock_proven_reads_and_keep_active_unknown()
 {
    // Positive: higher-specificity `animation-name: none` supersedes `animation: grow 1s`,
    // later unprefixed `animation: fade 1s` supersedes `-webkit-animation: grow 1s`,
    // and an inline `animation-name: none` resets stylesheet `animation: grow 1s`.
    let positive_html = r#"<!doctype html><html><head><style>
body{margin:0}
@keyframes grow{from{width:20px}to{width:200px}}
@keyframes fade{from{opacity:0}to{opacity:1}}
.box{width:100px;height:40px;animation:grow 1s}
.box.off{animation-name:none}
.prefixed{width:80px;height:30px;-webkit-animation:grow 1s;animation:fade 1s}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let positive_script = r#"
const main = document.querySelector('main');
const aEl = main.appendChild(document.createElement('div'));
aEl.className = 'box off';
const bEl = main.appendChild(document.createElement('div'));
bEl.className = 'prefixed';
const cEl = main.appendChild(document.createElement('div'));
cEl.className = 'box';
cEl.setAttribute('style', 'animation-name:none');
const a = aEl.getBoundingClientRect();
const b = bEl.getBoundingClientRect();
const c = cEl.getBoundingClientRect();
main.dataset.widths = [a.width, b.width, c.width].join('/');
"#;
    let dir = tempfile::tempdir().expect("positive fixture");
    let root = dir.path();
    write_document_app_fixture(root, positive_html, positive_html, positive_script, &[]);
    let report_path = root.join("report.json");
    let (response, stderr) = run_document_app_expand(
        root,
        "index.html#document",
        &root.join("expanded.json"),
        &["--execution-report", report_path.to_str().expect("report")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    assert!(
        response["execution"]["verification"].is_null(),
        "{response}"
    );
    let report = report_json(&report_path);
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{report}"
    );
    assert!(
        report["html"]
            .as_str()
            .is_some_and(|doc| doc.contains(r#"data-widths="100/80/100""#)),
        "{}",
        report["html"]
    );

    // Negative: lower-specificity `animation-name: none` cannot cancel higher-specificity `animation: grow 1s`.
    let negative_html = r#"<!doctype html><html><head><style>
body{margin:0}
@keyframes grow{from{width:20px}to{width:200px}}
.box{width:100px;height:40px;animation-name:none}
.box.on{animation:grow 1s}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let negative_script = r#"
const main = document.querySelector('main');
const aEl = main.appendChild(document.createElement('div'));
aEl.className = 'box on';
const a = aEl.getBoundingClientRect();
main.dataset.width = String(a.width);
"#;
    let neg_dir = tempfile::tempdir().expect("negative fixture");
    let neg_root = neg_dir.path();
    write_document_app_fixture(neg_root, negative_html, negative_html, negative_script, &[]);
    let neg_report_path = neg_root.join("report.json");
    let (neg_response, neg_stderr) = run_document_app_expand(
        neg_root,
        "index.html#document",
        &neg_root.join("expanded.json"),
        &[
            "--execution-report",
            neg_report_path.to_str().expect("report"),
        ],
    );
    assert_eq!(
        neg_response["execution"]["status"], "executed",
        "{neg_stderr} {neg_response}"
    );
    assert_eq!(
        neg_response["execution"]["verification"]["status"], "unverified",
        "{neg_response}"
    );
    assert_eq!(
        neg_response["execution"]["verification"]["reason"], "layout-read-unknown",
        "{neg_response}"
    );
    let neg_report = report_json(&neg_report_path);
    assert!(
        neg_report["measurementReads"]["nonFiniteAnswers"]["count"].as_u64() >= Some(1),
        "{neg_report}"
    );
}
