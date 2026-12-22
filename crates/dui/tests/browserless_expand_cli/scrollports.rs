//! Scroll containers and what is inside them.

use crate::expanded::{
    element_with_id, expanded_root, find_element_by_class, find_element_by_tag, literal_prop,
    report_json,
};
use crate::fixture::{run_execute_with_report, write_fixture};

#[test]
fn contained_scroll_viewport_separates_outer_geometry_from_unknown_contents() {
    for (parent, pane, inner, expected) in [
        ("", "", "height:20px", "80,76,80,80"),
        ("", "", "height:200px", "80,76,80,80"),
        (
            "",
            "",
            "height:max-content;content-visibility:auto;contain-intrinsic-size:auto 10rem",
            "80,76,80,80",
        ),
        (
            "",
            "",
            "position:fixed;top:500px;height:200px",
            "80,76,80,80",
        ),
        (
            "",
            "",
            "position:absolute;top:500px;height:200px",
            "80,76,80,80",
        ),
        (
            "display:flex;flex-direction:column;height:60px",
            "flex-shrink:0",
            "height:200px",
            "80,76,80,80",
        ),
        (
            "display:flex;flex-direction:column;height:60px",
            "",
            "height:200px",
            "50,46,50,50",
        ),
        ("", "height:auto", "height:20px", "24,20,24,24"),
        ("", "overflow:visible", "height:200px", "80,76,80,80"),
        ("", "width:var(--missing)", "height:200px", "80,76,80,80"),
        (
            "",
            "overflow:scroll;scrollbar-gutter:stable",
            "height:200px",
            "80,76,80,80",
        ),
        ("", "max-height:70px", "height:200px", "70,66,70,70"),
        ("", "height:auto", "height:200px", "204,200,204,204"),
        ("", "height:max-content", "height:20px", "24,20,24,24"),
        ("", "height:100%", "height:200px", "204,200,204,204"),
        ("", "contain:strict", "height:200px", "80,76,80,80"),
        (
            "",
            "writing-mode:vertical-lr",
            "height:200px",
            "NaN,NaN,NaN,NaN",
        ),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(
            directory.path(),
            &format!(
                r#"
const style=document.createElement('style');
style.textContent='body{{margin:0}} main{{display:block;{parent}}} .pane{{display:block;box-sizing:border-box;width:160px;height:80px;border:2px solid black;overflow:auto;contain:content;{pane}}} .inner{{{inner}}} .after{{display:block;height:10px;flex-shrink:0}}';
document.head.appendChild(style);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const pane=document.createElement('div'), inner=document.createElement('div'), after=document.createElement('div');
pane.className='pane';inner.className='inner';after.className='after';
inner.textContent='long long long long long long long long long long long long long long';
pane.appendChild(inner);root.appendChild(pane);root.appendChild(after);document.body.appendChild(root);
root.dataset.outer=[pane.offsetHeight,pane.clientHeight,pane.getBoundingClientRect().height,after.getBoundingClientRect().top].join(',');
root.dataset.inner=[pane.scrollHeight,pane.scrollWidth,inner.getBoundingClientRect().height].join(',');
pane.scrollTo(0,100);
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
        let reads = report_json(&report);
        assert_eq!(
            main["props"]["data-outer"]["value"], expected,
            "{parent} {pane} {inner} {}",
            reads["measurementReads"]
        );
        // The scroll extents stay unknown. A proven height of the content is its own height.
        let content = main["props"]["data-inner"]["value"]
            .as_str()
            .expect("inner sizes");
        let own = inner
            .rsplit_once("height:")
            .and_then(|(_, height)| height.strip_suffix("px"))
            .unwrap_or("NaN");
        assert!(
            content == "NaN,NaN,NaN" || content == format!("NaN,NaN,{own}"),
            "{parent} {pane} {inner} {content}"
        );
        assert!(
            reads["measurementReads"]["reads"]
                .as_array()
                .expect("reads")
                .iter()
                .any(|r| r["api"] == "scrollTo" && r["status"] == "unknown")
        );
        let port = find_element_by_class(&root, "pane").expect("pane");
        assert!(
            port["style"]
                .as_array()
                .expect("styles")
                .iter()
                .any(|s| s["property"] == "containment")
        );
    }
}

#[test]
fn contained_scroll_extents_require_the_whole_flow_at_the_time_of_the_read() {
    let unknown = "100,NaN,NaN,NaN,NaN,0,0,NaN";
    let tall = "100,164,240,164,86,64,0,22";
    for (css, before, after, expected) in [
        ("", "", "", tall),
        (".list{height:auto}", "", "", tall),
        (".row{height:20px}", "", "", "100,100,240,100,38,0,0,38"),
        (
            ".row{height:20px}.list{min-height:0}",
            "",
            "",
            "100,100,240,68,38,0,0,38",
        ),
        (".row{width:280px}", "", "", "100,164,280,164,86,64,40,22"),
        (
            ".root{width:240px;height:100px}.view{width:100%;height:100%;min-height:0;min-width:0}",
            "",
            "",
            tall,
        ),
        (
            ".list{display:block;height:210px;padding:0}.row{height:105px;overflow:hidden}",
            "first.textContent='Event';",
            "",
            "100,210,240,210,105,110,0,-5",
        ),
        (
            "",
            "",
            ".row{height:20px}",
            "100,164,240,164,86,64,0,22,100",
        ),
        (
            ".row{height:20px}",
            "",
            ".row{height:68px}",
            "100,100,240,100,38,0,0,38,164",
        ),
        (
            ".row{height:var(--missing)}",
            "",
            ".row{height:68px}",
            "NaN,NaN,NaN,NaN,NaN,0,0,NaN,164",
        ),
        (
            ".row{content-visibility:auto;contain-intrinsic-size:auto 10rem}",
            "",
            "",
            unknown,
        ),
        (".row{flex:1 1 0}", "", "", unknown),
        (".row{position:sticky;top:0}", "", "", unknown),
        (".row{transform:translateY(20px)}", "", "", unknown),
        (".list{gap:10%}", "", "", unknown),
        ("", "first.textContent='word'.repeat(60);", "", unknown),
    ] {
        let directory = tempfile::tempdir().expect("fixture");
        write_fixture(directory.path(), &r#"
const style=document.createElement('style');
style.textContent='body{margin:0}*{box-sizing:border-box}.view{display:block;overflow:auto;contain:content;width:240px;height:100px}.list{display:flex;flex-direction:column;gap:8px;padding:10px 0;min-height:100%;height:max-content}.row{display:block;flex:none;height:68px;width:100%}EXTRA';
document.head.appendChild(style);
function add(parent,cls,tag='div'){const n=document.createElement(tag);n.className=cls;parent.appendChild(n);return n}
const root=add(document.body,'root','main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const view=add(root,'view'),list=add(view,'list'),first=add(list,'row'),last=add(list,'row');
BEFORE
const vals=[view.clientHeight,view.scrollHeight,view.scrollWidth,list.getBoundingClientRect().height,last.getBoundingClientRect().top];
view.scrollTo({top:500,left:500,behavior:'instant'});
vals.push(view.scrollTop,view.scrollLeft,last.getBoundingClientRect().top);
if ('AFTER') {style.textContent+='AFTER';vals.push(view.scrollHeight)}
root.dataset.measured=vals.join(',');
"#.replace("EXTRA",css).replace("BEFORE",before).replace("AFTER",after));
        let out = directory.path().join("expanded.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let main = find_element_by_tag(&root, "main").expect("main");
        let report = report_json(&report);
        let measurements = &report["measurementReads"];
        assert_eq!(
            main["props"]["data-measured"]["value"], expected,
            "{css} {before} {after} {measurements}"
        );
        assert_eq!(
            measurements["unresolvedScrolls"],
            u32::from(expected.contains("NaN"))
        );
        if css.contains("content-visibility") {
            let rounds = report["layoutBridge"]["rounds"].as_array().expect("rounds");
            assert!(
                rounds.last().expect("last round")["unresolvedMeasurementEvidence"]
                    .as_array()
                    .expect("evidence")
                    .iter()
                    .any(|r| r["contentVisibility"]["skipped"] == "unverified"
                        && r["contentVisibility"]["rememberedSize"] == "unverified")
            );
        }
    }
}

#[test]
fn contained_scroll_offset_requires_unchanged_measured_bounds() {
    for mutation in ["", "child.style.height='130px'; view.scrollBy(0,-5)"] {
        let directory = tempfile::tempdir().expect("fixture");
        write_fixture(directory.path(), &r#"
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
document.body.appendChild(root);
const view=document.createElement('div'),child=document.createElement('div');
view.id='port';
view.style.cssText='display:block;box-sizing:border-box;contain:content;overflow:auto;width:100px;height:40px';
child.style.cssText='display:block;width:120px;height:150px';
root.appendChild(view);view.appendChild(child);
view.scrollTo(200,200);
MUTATION
"#.replace("MUTATION",mutation));
        let out = directory.path().join("expanded.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let port = element_with_id(&root, "port").expect("port");
        let measurements = &report_json(&report)["measurementReads"];
        assert_eq!(
            measurements["unresolvedScrolls"],
            u32::from(!mutation.is_empty())
        );
        assert_eq!(
            measurements["reads"][0]["answer"],
            serde_json::json!({"top":110,"left":20}),
            "{measurements}"
        );
        assert_eq!(
            literal_prop(port, "data-dui-scroll-top"),
            mutation.is_empty().then_some("110")
        );
        assert_eq!(
            literal_prop(port, "data-dui-scroll-max-left"),
            mutation.is_empty().then_some("20")
        );
    }
}

#[test]
fn contained_column_resize_uses_delivery_state_and_keeps_unknown_history_pending() {
    for (change, expected) in [
        ("", Some("144")),
        (".row{height:20px}", Some("80")),
        (
            ".row{content-visibility:auto;contain-intrinsic-size:auto 10rem}",
            None,
        ),
    ] {
        let directory = tempfile::tempdir().expect("fixture");
        write_fixture(directory.path(), &r#"
const style=document.createElement('style');
style.textContent='*{box-sizing:border-box}.view{display:block;overflow:auto;contain:content;width:240px;height:100px}.list{display:flex;flex-direction:column;gap:8px;padding:10px 0;min-height:100%;height:max-content}.row{display:block;flex:none;height:68px;width:100%}';
document.head.appendChild(style);
function add(parent,cls,tag='div'){const n=document.createElement(tag);n.className=cls;parent.appendChild(n);return n}
const root=add(document.body,'root','main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const list=add(add(root,'view'),'list');
add(list,'row');add(list,'row');
new ResizeObserver(([entry])=>{root.dataset.size=String(entry.contentRect.height)}).observe(list);
style.textContent+='CHANGE';
"#.replace("CHANGE",change));
        let out = directory.path().join("expanded.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let main = find_element_by_tag(&root, "main").expect("main");
        assert_eq!(literal_prop(main, "data-size"), expected);
        let report = report_json(&report);
        let measurements = &report["measurementReads"];
        assert_eq!(
            measurements["pendingResizes"],
            u32::from(expected.is_none())
        );
        if expected.is_some() {
            assert_eq!(measurements["reads"][0]["deliveryTime"], true);
        }
    }
}
