//! Pages with one element whose box is not known (#2762).

use crate::expanded::report_json;
use crate::fixture::{run_expand, write_fixture};

/// A field without a width is as wide as its font makes it, which is not known here. The blocks
/// around it do not depend on that, so their observers are called.
#[test]
fn a_field_of_unknown_width_does_not_stop_the_observers_around_it() {
    std::thread::scope(|scope| {
        for (width, height) in [("390", "844"), ("1440", "920")] {
            scope.spawn(move || {
                let directory = tempfile::tempdir().expect("fixture");
                let root = directory.path();
                write_fixture(
                    root,
                    r#"
const host=document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
document.body.style.margin='0';
host.innerHTML='<div id="before" style="height:1200px"></div><input id="field">'+
  '<div id="after" style="height:1200px"></div>';
for(const id of ['before','after']){
  new IntersectionObserver(entries=>{
    if(entries.some(entry=>entry.isIntersecting)) host.setAttribute(`data-${id}`,'seen');
  }).observe(document.getElementById(id));
}
"#,
                );
                let path = root.join("report.json");
                let (response, stderr) = run_expand(
                    root,
                    &root.join("expanded.json"),
                    &[
                        "--execute",
                        "--execution-report",
                        path.to_str().expect("path"),
                        "--width",
                        width,
                        "--height",
                        height,
                    ],
                );
                assert_eq!(response["execution"]["status"], "executed", "{stderr}");
                let report = report_json(&path);
                let html = report["html"].as_str().expect("document");
                for mark in ["data-before=\"seen\"", "data-after=\"seen\""] {
                    assert!(
                        html.contains(mark),
                        "{mark} at {width}: {html}\n{}",
                        report["measurementReads"]
                    );
                }
            });
        }
    });
}

/// Chrome 159.0.8154.112 on Linux at both sizes: a `span` without content is a rectangle
/// without a size, and its observer is called once with `isIntersecting` and a ratio of 1.
#[test]
fn an_observer_of_an_empty_inline_box_between_blocks_is_called() {
    std::thread::scope(|scope| {
        for (width, height) in [("390", "844"), ("1440", "920")] {
            scope.spawn(move || {
                let directory = tempfile::tempdir().expect("fixture");
                let root = directory.path();
                write_fixture(
                    root,
                    r#"
const host=document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
document.body.style.margin='0';
host.innerHTML='<div style="height:100px"></div><span id="mark"></span><div style="height:100px"></div>';
const mark=document.getElementById('mark');
new IntersectionObserver(entries=>{
  const {x,y,width,height}=mark.getBoundingClientRect();
  host.setAttribute('data-mark',[...entries.map(entry=>[entry.isIntersecting,entry.intersectionRatio]),x,y,width,height].join());
}).observe(mark);
"#,
                );
                let path = root.join("report.json");
                let (response, stderr) = run_expand(
                    root,
                    &root.join("expanded.json"),
                    &[
                        "--execute",
                        "--execution-report",
                        path.to_str().expect("path"),
                        "--width",
                        width,
                        "--height",
                        height,
                    ],
                );
                assert_eq!(response["execution"]["status"], "executed", "{stderr}");
                let report = report_json(&path);
                let html = report["html"].as_str().expect("document");
                let mark = "data-mark=\"true,1,0,100,0,0\"";
                assert!(
                    html.contains(mark),
                    "{mark} at {width}: {html}\n{}",
                    report["measurementReads"]
                );
            });
        }
    });
}
