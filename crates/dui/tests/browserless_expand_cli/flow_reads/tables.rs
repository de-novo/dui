//! Reads of table boxes.

use crate::document_fixture::{run_document_app_expand, write_document_app_fixture};
use crate::expanded::{expanded_root, find_element_by_tag, report_json};
use crate::fixture::{run_execute_with_report, write_fixture};
use serde_json::Value;

#[test]
fn static_offsets_before_unresolved_table_require_an_independent_block_chain() {
    // With table-layout and border-spacing modeled, the fixed table is proven in
    // every case: its used width is the greatest of the width property, the
    // min-width and the column sum plus spacing (CSS 2.1 §17.5.2.1), matching the
    // reference browser. Cases that broke the static offset chain before only did
    // so because the unresolved table poisoned it; the chain itself is independent.
    for (body, main, spacing, expected) in [
        ("margin:0", "", 0, "19,13"),
        ("margin:0", "", 32, "19,13"),
        ("margin:8px", "", 32, "NaN,NaN"),
        ("margin:0", "position:relative", 32, "19,13"),
        ("margin:0", "overflow:auto", 32, "19,13"),
        ("margin:0", "display:flex", 32, "19,13"),
        ("margin:0", "display:inline-block", 0, "19,13"),
        ("margin:0", "display:inline-block", 32, "19,13"),
    ] {
        let html = format!(
            r#"<!doctype html><html><head><style>
body{{{body}}}main{{display:block;padding:13px 19px;{main}}}
section{{width:100%;height:144px}}
table{{width:320px;table-layout:fixed;border-collapse:separate;border-spacing:{spacing}px;min-width:640px}}
td{{width:320px;height:40px;padding:0}}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#
        );
        let script = r#"
const host = document.querySelector('main');
host.innerHTML = '<section></section><table><tbody><tr><td></td><td></td></tr></tbody></table>';
const first = host.firstChild;
host.dataset.result = [first.offsetLeft,first.offsetTop].join(',');
host.dataset.table = String(host.lastChild.offsetWidth);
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
            settled.contains(&format!("data-result=\"{expected}\"")),
            "{body} {main} {spacing} {settled}"
        );
        let table_width = if spacing == 0 { "640" } else { "736" };
        assert!(
            settled.contains(&format!("data-table=\"{table_width}\"")),
            "{body} {main} {spacing} {settled}"
        );
        assert_eq!(report["layoutBridge"]["converged"], true);
    }
}

#[test]
fn zero_width_flex_text_does_not_expand_a_scroll_table() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet=document.createElement('style');
sheet.textContent='body{margin:0} main{display:block;width:240px;overflow:auto} .wrap{display:table;min-width:100%} .row{display:flex} .label{flex:none;width:36px} .item{width:0;flex:1 1 0%;overflow:hidden} .single{white-space:nowrap}';
document.head.appendChild(sheet);
function add(parent, tag, cls) {
  const n=document.createElement(tag);
  n.className=cls;
  parent.appendChild(n);
  return n;
}
const root=add(document.body,'main','root');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const boxes=[];
for (const mode of ['normal','single']) {
  const wrap=add(root,'div','wrap'), row=add(wrap,'div','row');
  add(row,'div','label');
  const item=add(row,'div','item '+mode);
  item.textContent='long word '.repeat(15);
  boxes.push(wrap,row,item);
}
root.dataset.widths=boxes.map(el=>el.getBoundingClientRect().width).join(',');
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
    let main = find_element_by_tag(&root, "main").expect("main");
    assert_eq!(
        main["props"]["data-widths"]["value"],
        "240,240,204,240,240,204",
        "{}",
        report_json(&report)["measurementReads"]
    );
}

#[test]
fn table_cell_probes_keep_flex_distribution_and_unknown_reads() {
    for (extra, expected) in [
        ("", "240,240,120,120,240"),
        (
            "content-visibility:auto;contain-intrinsic-size:auto 4rem",
            "NaN,NaN,NaN,NaN,NaN",
        ),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(
            directory.path(),
            &format!(
                r#"
const sheet=document.createElement('style');
sheet.textContent='body{{margin:0}}main{{display:block;width:240px}}.table{{display:table;min-width:100%}}.row{{display:table-row}}.cell{{display:table-cell}}.flex{{display:flex}}.item{{width:0;flex:1 1 0%;overflow:hidden}}.first{{min-width:80px}}.extra{{{extra}}}';
document.head.appendChild(sheet);
function add(p,cls,tag='div') {{
  const n=document.createElement(tag);n.className=cls;p.appendChild(n);return n;
}}
const root=add(document.body,'root','main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const table=add(root,'table'),cell=add(add(table,'row'),'cell'),flex=add(cell,'flex');
const first=add(flex,'item first'),second=add(flex,'item');
first.textContent='First';second.textContent='Second';
add(cell,'extra').textContent='Details';
const blank=add(add(add(root,'table'),'row'),'cell');
add(blank,'empty');
root.dataset.widths=[table,cell,first,second,blank].map(el=>el.getBoundingClientRect().width).join(',');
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
            main["props"]["data-widths"]["value"],
            expected,
            "{}",
            report_json(&report)["measurementReads"]
        );
    }
}

#[test]
fn fixed_table_preserves_registered_spacing_provenance_and_unresolved_cases() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let html = r#"<!doctype html><html><head><style>
@property --horizontal {syntax:"<length>";inherits:false;initial-value:0px}
@property --vertical {syntax:"<length>";inherits:false;initial-value:0px}
:root{--unit:0.25rem}
table{width:300px;table-layout:fixed;border-collapse:separate;--horizontal:calc(var(--unit) * .5);--vertical:4px;border-spacing:var(--horizontal) var(--vertical)}
.bad{--horizontal:orange}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    write_document_app_fixture(
        root,
        html,
        html,
        r#"
const row = '<tr><td>Alpha</td><td>Beta</td></tr>';
document.querySelector('main').innerHTML='<table>'+row+'</table><table class="bad">'+row+'</table>';
"#,
        &[],
    );
    let out = root.join("expanded.json");
    let (response, stderr) = run_document_app_expand(root, "index.html#document", &out, &[]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let model = report_json(&out);
    fn collect_tables<'a>(node: &'a Value, tables: &mut Vec<&'a Value>) {
        if node["tag"] == "table" {
            tables.push(node);
        }
        for child in node["children"].as_array().into_iter().flatten() {
            collect_tables(child, tables);
        }
    }
    fn collect_unmodeled<'a>(node: &'a Value, entries: &mut Vec<&'a Value>) {
        if let Some(styles) = node["unmodeledStyle"].as_array() {
            entries.extend(
                styles
                    .iter()
                    .filter(|e| e["cssProperty"] == "border-spacing"),
            );
        }
        for child in node["children"].as_array().into_iter().flatten() {
            collect_unmodeled(child, entries);
        }
    }
    let mut unmodeled = Vec::new();
    collect_unmodeled(&model["components"][0]["root"], &mut unmodeled);
    assert!(unmodeled.is_empty(), "{unmodeled:?}");
    let mut tables = Vec::new();
    collect_tables(&model["components"][0]["root"], &mut tables);
    assert_eq!(tables.len(), 2, "{tables:?}");
    // `border-spacing` is a modeled property now, so the winners cascade into the
    // typed pair with their var() provenance instead of unmodeled evidence.
    // css-properties-values-api-1 §3: the second table's `--horizontal: orange`
    // violates the registered `<length>` syntax at computed-value time and resets
    // to the registered initial 0px. CSS 2.1 §17.6.1 computes both axes to
    // absolute lengths, so calc(0.25rem * .5) at the proven 16px root is 2px.
    for (table, horizontal) in [(tables[0], 2.0), (tables[1], 0.0)] {
        let entries: Vec<&Value> = table["style"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|entry| entry["property"] == "borderSpacing")
            .collect();
        assert_eq!(entries.len(), 1, "{table}");
        assert!(
            entries[0]["from"]["text"]
                .as_str()
                .is_some_and(|text| text.contains("var(--horizontal)")),
            "{entries:?}"
        );
        for (axis, expected) in [("horizontal", horizontal), ("vertical", 4.0)] {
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
                Some(expected),
                "{axis}: {entries:?}"
            );
        }
    }
}
