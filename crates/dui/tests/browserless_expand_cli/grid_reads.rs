//! Reads in grid layout.

use crate::document_fixture::{run_document_app_expand, write_document_app_fixture};
use crate::expanded::{expanded_root, find_element_by_tag, report_json, style_entries};
use crate::fixture::{run_execute_with_report, write_fixture};
use serde_json::Value;

#[test]
fn inline_grid_tracks_preserve_measurable_siblings_and_important_winners() {
    let fixed = "2.25rem repeat(24,minmax(0px, 1fr))";
    let auto = "repeat(auto-fit,minmax(90px,1fr))";
    for (inline, rule, minimum, expected) in [
        (
            "",
            "grid-template-columns:repeat(auto-fit,minmax(90px,1fr))",
            true,
            "138,138,20",
        ),
        (
            auto,
            "grid-template-columns:60px repeat(24,1fr)",
            true,
            "138,138,20",
        ),
        (
            auto,
            "grid-template-columns:60px repeat(24,1fr)!important",
            false,
            "60,9,20",
        ),
        (
            fixed,
            "grid-template-columns:repeat(auto-fit,minmax(90px,1fr))!important",
            true,
            "138,138,20",
        ),
        (fixed, "", false, "36,10,20"),
        (
            fixed,
            "grid-template-columns:repeat(auto-fit,minmax(90px,1fr))",
            false,
            "36,10,20",
        ),
        (
            fixed,
            "grid-template-columns:60px repeat(24,1fr)!important",
            false,
            "60,9,20",
        ),
    ] {
        let html = r#"<!doctype html><html><head><style>
body{margin:0}main{display:grid;width:276px;height:20px;RULE}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#.replace("RULE",rule);
        let script = r#"
const host = document.querySelector('main');
host.innerHTML = '<div></div><div></div>';
host.after(document.createElement('aside'));
if ('INLINE') host.style.gridTemplateColumns = 'INLINE';
host.dataset.result = [host.firstChild.offsetWidth,host.lastChild.offsetWidth,host.nextSibling.offsetTop].join(',');
"#.replace("INLINE",inline);
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, &html, &html, &script, &[]);
        let path = root.join("report.json");
        let out = root.join("expanded.json");
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &out,
            &["--execution-report", path.to_str().expect("path")],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let report = report_json(&path);
        let expanded = expanded_root(&out, "index.html#document");
        let main = find_element_by_tag(&expanded, "main").expect("main");
        assert_eq!(
            style_entries(main, "gridTemplateColumns").is_empty(),
            minimum,
            "{inline} {rule}"
        );
        assert_eq!(
            !style_entries(main, "gridColumnMinimum").is_empty(),
            minimum,
            "{rule} {:?}",
            style_entries(main, "gridTemplateColumns")
        );
        assert!(
            report["html"]
                .as_str()
                .expect("html")
                .contains(&format!("data-result=\"{expected}\"")),
            "{rule} {} {}",
            report["html"],
            report["measurementReads"]
        );
        assert_eq!(report["measurementReads"]["nonFiniteAnswers"]["count"], 0);
    }
}

fn grid_placement_report(extra: &str) -> Value {
    let html = r#"<!doctype html><html><head><style>
body { margin: 0 }
main { display: grid; box-sizing: border-box; width: 300px; min-width: 300px; max-width: 300px;
  grid-auto-flow: column; grid-template-rows: 30px 30px; grid-auto-columns: 40px 70px;
  gap: 5px; justify-content: start; align-content: start }
EXTRA
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#.replace("EXTRA", extra);
    let script = r#"
const host = document.querySelector('main');
host.innerHTML = '<div></div><div></div><div></div><div></div><div></div>';
host.dataset.result = Array.from(host.children, child => {
  const r = child.getBoundingClientRect();
  return [r.x, r.y, r.width, r.height].join(',');
}).join('|');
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
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    report_json(&path)
}

#[test]
fn grid_placement_proves_fixed_inline_axis_without_query_dependencies() {
    for css in [
        "",
        "main{contain:inline-size}",
        "main{contain:size}",
        "main{container:panel/inline-size}",
    ] {
        let report = grid_placement_report(css);
        let html = report["html"].as_str().expect("html");
        assert!(
            html.contains(
                r#"data-result="0,0,40,30|0,35,40,30|45,0,70,30|45,35,70,30|120,0,40,30""#
            ),
            "{css} {html} {}",
            report["layoutBridge"]["rounds"]
                .as_array()
                .expect("rounds")
                .last()
                .expect("round")
        );
        assert_eq!(report["measurementReads"]["nonFiniteAnswers"]["count"], 0);
    }
}

#[test]
fn grid_placement_invalid_computed_value_resets_to_auto_not_the_previous_width() {
    let report = grid_placement_report("main{grid-auto-columns:var(--missing)}");
    let html = report["html"].as_str().expect("html");
    assert!(
        html.contains(r#"data-result="0,0,0,30|0,35,0,30|5,0,0,30|5,35,0,30|10,0,0,30""#),
        "{html}"
    );
}

#[test]
fn grid_placement_decides_query_dependent_geometry_from_a_proven_container() {
    let report = grid_placement_report(
        "main{container:panel/inline-size}@container panel (width > 20px){div{width:25px}}",
    );
    let html = report["html"].as_str().expect("html");
    assert!(
        html.contains(r#"data-result="0,0,25,30|0,35,25,30|45,0,25,30|45,35,25,30|120,0,25,30""#),
        "{html} {}",
        report["layoutBridge"]
    );
    assert_eq!(report["measurementReads"]["nonFiniteAnswers"]["count"], 0);
}

#[test]
fn grid_placement_keeps_unsupported_and_query_dependent_geometry_unknown() {
    for css in [
        "main{contain:inline-size;max-width:none}",
        "main{contain:inline-size layout}",
        "main{container-type:size}",
        "main{grid-auto-flow:column dense}",
        "main{grid-auto-columns:fit-content(20px)}",
        "body{writing-mode:vertical-rl}main{contain:inline-size}",
    ] {
        let report = grid_placement_report(css);
        assert_eq!(
            report["measurementReads"]["nonFiniteAnswers"]["count"], 5,
            "{css} {}",
            report["html"]
        );
    }
}

#[test]
fn later_rows_do_not_taint_independent_observers_or_resolve_their_own_unknowns() {
    let columns = "grid-template-columns:repeat(2,minmax(0,1fr))";
    for (stack, grid, first, later, expected) in [
        ("", "", "", "", "320,320"),
        ("", columns, "grid-column:span 2", "", "320,320"),
        ("", columns, "grid-column:span 2 / span 2", "", "320,320"),
        ("", columns, "grid-column:1 / 3", "", "320,NaN"),
        ("", "row-gap:5%", "", "", "320,NaN"),
        ("", "justify-content:center", "", "", "320,NaN"),
        ("", columns, "", "", "320,160"),
        (
            "",
            "grid-template-columns:1fr 1fr",
            "grid-column:span 2",
            "",
            "320,NaN",
        ),
        ("", "", "", "overflow:visible", "320,NaN"),
        ("", "height:180px", "", "", "320,NaN"),
        ("", "grid-auto-flow:dense", "", "", "NaN,NaN"),
        ("", "", "", "order:-1", "320,NaN"),
        ("", "", "grid-row:span 2", "", "320,NaN"),
        ("height:320px", "", "", "", "NaN,NaN"),
        ("max-height:320px", "", "", "", "NaN,NaN"),
        ("justify-content:center", "", "", "", "NaN,NaN"),
        ("overflow:auto", "", "", "", "NaN,NaN"),
    ] {
        let html = format!(
            r#"<!doctype html><html><head><style>
body{{margin:0}}main{{display:flex;flex-direction:column;width:320px;{stack}}}
header{{height:32px}}article{{display:grid;{grid}}}
section{{display:flex;flex-direction:column;overflow:hidden;{first}}}
aside{{overflow:hidden;{later}}}
div{{height:144px;width:100%}}
table{{width:640px;border-collapse:separate;border-spacing:8px;table-layout:fixed}}
figure{{margin:0;container-type:inline-size;width:100%}}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#
        );
        let script = r#"
const host=document.querySelector('main');
host.innerHTML='<header></header><article><section><div></div></section><aside><table><tbody><tr><td></td></tr></tbody></table><figure></figure></aside></article>';
const early=document.querySelector('header'),chart=document.querySelector('section div');
host.dataset.widths=[early.offsetWidth,chart.offsetWidth].join(',');
host.dataset.later=String(document.querySelector('table').offsetWidth);
new ResizeObserver(entries=>{host.dataset.chart=String(entries[0].contentRect.width)}).observe(chart);
"#;
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, &html, &html, script, &[]);
        let path = root.join("report.json");
        let out = root.join("expanded.json");
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &out,
            &["--execution-report", path.to_str().expect("path")],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let report = report_json(&path);
        let settled = report["html"].as_str().expect("html");
        assert!(
            settled.contains(&format!("data-widths=\"{expected}\"")),
            "{stack} {grid} {first} {later} {settled}"
        );
        // The fixed table's own width is now proven from the typed model:
        // 640px definite, matching the reference browser. Only dense auto-flow
        // keeps the item order unproven, which still blocks the read.
        let later_expected = if grid == "grid-auto-flow:dense" {
            "NaN"
        } else {
            "640"
        };
        assert!(
            settled.contains(&format!("data-later=\"{later_expected}\"")),
            "{stack} {grid} {first} {later} {settled}"
        );
        assert_eq!(
            settled.contains("data-chart=\"320\""),
            expected == "320,320",
            "{settled}"
        );
        assert_eq!(report["layoutBridge"]["converged"], true);
    }
}

#[test]
fn single_row_grid_isolates_only_proven_sibling_rectangles() {
    let unknown = "NaN,NaN,NaN,NaN";
    for (grid, item, expected) in [
        ("", "", "0,0,100,60"),
        ("grid-template-rows:120px", "height:auto", "0,0,100,60"),
        (
            "grid-template-columns:minmax(0,1fr)",
            "grid-column-start:1;grid-row-start:1",
            "0,0,240,60",
        ),
        ("height:auto", "", unknown),
        ("grid-template-columns:1fr 1fr", "", unknown),
        ("grid-template-columns:minmax(0,1fr)", "", unknown),
        ("grid-auto-rows:min-content", "", unknown),
        ("align-items:baseline", "", unknown),
        ("align-content:center", "", unknown),
        ("overflow:auto", "", unknown),
        ("writing-mode:vertical-rl", "", unknown),
        ("", "min-height:auto", unknown),
        ("", "grid-column:span 2", unknown),
        ("", "grid-column-start:4;grid-row-start:1", unknown),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(
            directory.path(),
            &format!(
                r#"
const sheet=document.createElement('style');
sheet.textContent='body{{margin:0}}main{{display:grid;width:240px;height:120px;overflow:hidden;grid-template-columns:100px minmax(0,1fr);{grid}}}.item{{display:flex;flex-direction:column;min-height:0;min-width:0;height:100%;{item}}}.target{{width:100%;height:50%;flex:none}}.unknown{{flex:none;width:720px;height:600px;content-visibility:auto;contain-intrinsic-size:auto 4rem}}';
document.head.appendChild(sheet);
function add(parent,cls,tag='div') {{
  const n=document.createElement(tag);
  n.className=cls;parent.appendChild(n);return n;
}}
const root=add(document.body,'root','main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const target=add(add(root,'item'),'target'),sibling=add(root,'item');
const child=add(sibling,'unknown');
child.textContent='Details';
const rect=target.getBoundingClientRect();
root.dataset.rect=[rect.x,rect.y,rect.width,rect.height].join(',');
root.dataset.unknown=[root,sibling,child].map(n=>n.getBoundingClientRect().width).join(',');
"#
            ),
        );
        let out = directory.path().join("expanded.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let main = find_element_by_tag(&root, "main").expect("main");
        assert_eq!(
            main["props"]["data-rect"]["value"],
            expected,
            "{grid} {item} {}",
            report_json(&report)["measurementReads"]
        );
        assert_eq!(
            main["props"]["data-unknown"]["value"], "NaN,NaN,NaN",
            "{grid} {item}"
        );
    }
}

#[test]
fn content_sized_field_and_percentage_scrollport_share_column_space() {
    // The known sizes are those of Chrome 161; the content height of the view stays unknown.
    let unknown = "NaN,NaN,NaN,NaN,NaN,NaN";
    let known = "56,280,164,164,NaN,NaN";
    for (field, change, sizing, extra, expected) in [
        ("", "", "", "", known),
        ("max-height:56px", "field.value='a\\nb\\nc'", "", "", known),
        // Three lines of 20px and the padding.
        (
            "max-height:80px",
            "field.value='a\\nb\\nc'",
            "",
            "",
            "80,280,140,140,NaN,NaN",
        ),
        // The text of the field sets its height. Chrome sets the text of a text area in 14px
        // monospace, 30 characters in a line of 256px.
        ("", "field.value='Hi'", "", "", known),
        ("", "field.textContent='a\\nb\\nc'", "", "", unknown),
        (
            "",
            "field.setAttribute('placeholder','more text '.repeat(12))",
            "",
            "",
            "100,280,120,120,NaN,NaN",
        ),
        ("padding:20px 0", "", "", "", "60,280,160,160,NaN,NaN"),
        ("width:50px", "", "", "", "140,280,80,80,NaN,NaN"),
        ("width:auto", "", "", "", known),
        (
            "font-size:36px;line-height:40px",
            "",
            "",
            "",
            "100,280,120,120,NaN,NaN",
        ),
        ("line-height:normal", "", "", "", known),
        ("resize:both", "", "", "", known),
        ("", "", "", "textarea::placeholder{font-size:40px}", unknown),
        ("", "", "flex-basis:auto", "", unknown),
        ("", "", "", ".view{min-height:auto}", unknown),
        ("", "", "", ".view{width:var(--missing)}", unknown),
        ("", "", "", "main{height:auto}", unknown),
        ("", "", "", "main{grid-template-columns:40px 1fr}", unknown),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(
            directory.path(),
            &format!(
                r#"
const sheet=document.createElement('style');
sheet.textContent=`
body{{margin:0}} *{{box-sizing:border-box}}
main{{display:grid;width:320px;height:220px;overflow:hidden;grid-template-columns:40px minmax(0,1fr)}}
.column{{display:flex;flex-direction:column;min-height:0;min-width:0;height:100%}}
.middle{{display:flex;flex-direction:column;overflow:hidden;flex:1 1 0%;width:100%;height:100%;min-height:0;{sizing}}}
.view{{contain:content;overflow-y:auto;width:100%;height:100%;min-width:0;min-height:0}}
.child{{height:500px;content-visibility:auto;contain-intrinsic-size:auto 20px}}
.foot{{width:100%;flex:none}}
textarea{{display:block;field-sizing:content;resize:none;width:100%;padding:10px 12px;min-height:56px;line-height:20px;font-size:14px;border:0;white-space:pre-wrap;{field}}}
{extra}`;
document.head.appendChild(sheet);
function add(parent,cls,tag='div'){{
  const n=document.createElement(tag);n.className=cls;parent.appendChild(n);return n;
}}
const root=add(document.body,'root','main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
add(root,'column');
const outer=add(root,'column'),middle=add(outer,'middle'),view=add(middle,'view');
add(middle,'overlay').style.position='absolute';
const child=add(view,'child'),field=add(add(outer,'foot'),'field','textarea');
field.setAttribute('placeholder','Write a message');
{change};
const rect=view.getBoundingClientRect();
root.dataset.measured=[field.getBoundingClientRect().height,rect.width,rect.height,view.clientHeight,view.scrollHeight,child.getBoundingClientRect().height].join(',');
"#
            ),
        );
        let out = directory.path().join("expanded.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let main = find_element_by_tag(&root, "main").expect("main");
        assert_eq!(
            main["props"]["data-measured"]["value"],
            expected,
            "{field} {change} {sizing} {extra} {}",
            report_json(&report)["measurementReads"]
        );
    }
}
