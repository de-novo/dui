//! Lists that draw only the rows in view.

use crate::document_fixture::{run_document_app_expand_size, write_document_app_fixture};
use crate::expanded::report_json;
use crate::fixture::write_document_inputs_with_overlay_scrollbars;

#[test]
fn initial_virtualized_range_uses_scrollport_clipping_at_read_time() {
    let html = r#"<!doctype html><html><head><style>
body{margin:0}
main{position:absolute;inset:0}
.frame{position:absolute;left:20px;right:20px;top:80px;height:420px}
.host{position:absolute;left:0;top:0;width:100%;height:100%;display:flex;flex-direction:column;overflow:hidden}
.view{position:relative;height:100%;display:flex;flex-direction:column;font-size:14px;line-height:20px}
.scroller{display:flex;align-items:flex-start;position:relative;height:100%;overflow-x:auto}
.gutter{flex-shrink:0;display:flex;height:100%;box-sizing:border-box;width:28px;inset-inline-start:0}
.gutterColumn{display:flex;flex-direction:column;flex-shrink:0;box-sizing:border-box;min-height:100%;overflow:hidden}
.gutterElement{box-sizing:border-box;padding:0 3px 0 5px;min-width:20px;text-align:right;white-space:nowrap}
.content{margin:0;flex-grow:2;flex-shrink:0;display:block;white-space:pre;box-sizing:border-box;min-height:100%;padding:4px 0}
.row{display:block;padding:0 2px 0 6px}
.gap{display:block}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const total = 79;
const estimate = 14;
const initialCount = 36;
const overscan = 500;
const host = document.querySelector('main');
const frame = host.appendChild(document.createElement('div'));
frame.className = 'frame';
const box = frame.appendChild(document.createElement('div'));
box.className = 'host';
const view = box.appendChild(document.createElement('div'));
view.className = 'view';
const scroller = view.appendChild(document.createElement('div'));
scroller.className = 'scroller';
const gutter = scroller.appendChild(document.createElement('aside'));
gutter.className = 'gutter';
gutter.style.minHeight = (total * estimate) + 'px';
gutter.style.position = 'sticky';
const gutterColumn = gutter.appendChild(document.createElement('div'));
gutterColumn.className = 'gutterColumn';
const content = scroller.appendChild(document.createElement('article'));
content.className = 'content';
function render(count) {
  content.textContent = '';
  gutterColumn.textContent = '';
  for (let i = 0; i < count; i++) {
    const row = content.appendChild(document.createElement('div'));
    row.className = 'row';
    if (i % 9 === 3) {
      row.appendChild(document.createElement('br'));
    } else {
      const first = row.appendChild(document.createElement('span'));
      first.textContent = 'row';
      const second = row.appendChild(document.createElement('span'));
      second.textContent = ' ' + (i + 1);
    }
    const number = gutterColumn.appendChild(document.createElement('div'));
    number.className = 'gutterElement';
    number.style.height = estimate + 'px';
    number.textContent = String(i + 1);
  }
  if (count < total) {
    const gap = content.appendChild(document.createElement('div'));
    gap.className = 'gap';
    gap.style.height = ((total - count) * estimate) + 'px';
  }
}
function visibleContentBottom() {
  const rect = content.getBoundingClientRect();
  const win = content.ownerDocument.defaultView;
  let top = Math.max(0, rect.top);
  let bottom = Math.min(win.innerHeight, rect.bottom);
  for (let parent = content.parentElement; parent && parent !== document.body; parent = parent.parentElement) {
    const style = win.getComputedStyle(parent);
    if ((parent.scrollHeight > parent.clientHeight || parent.scrollWidth > parent.clientWidth) && style.overflow !== 'visible') {
      const parentRect = parent.getBoundingClientRect();
      top = Math.max(top, parentRect.top);
      bottom = Math.min(parent === content.parentElement ? win.innerHeight : bottom, parentRect.bottom);
    }
  }
  return Math.max(top, bottom) - (rect.top + 4);
}
render(initialCount);
const visibleBottom = visibleContentBottom();
let count = initialCount;
if (overscan < visibleBottom + 10) {
  count = Math.min(total, Math.ceil((visibleBottom + overscan) / estimate));
  render(count);
}
host.dataset.visibleBottom = String(visibleBottom);
host.dataset.count = String(count);
host.dataset.metrics = [scroller.scrollHeight, scroller.clientHeight, content.getBoundingClientRect().height].join('/');
host.dataset.scrollPosition = [scroller.scrollLeft, scroller.scrollTop].join('/');
host.dataset.overscan = String(overscan);
"#;
    for (width, height) in [(1440.0, 920.0), (768.0, 1024.0), (390.0, 844.0)] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, html, html, script, &[]);
        let path = root.join("report.json");
        let inputs = write_document_inputs_with_overlay_scrollbars(root);
        let (response, stderr) = run_document_app_expand_size(
            root,
            "index.html#document",
            width,
            height,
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
            "{width}x{height}: {stderr} {response}"
        );
        let report = report_json(&path);
        let document = report["html"].as_str().expect("document");
        assert!(
            document.contains(r#"data-scroll-position="0/0""#),
            "{width}x{height}: {document}"
        );
        assert!(
            document.contains(r#"data-overscan="500""#),
            "{width}x{height}: {document}"
        );
        assert!(
            document.contains(r#"data-visible-bottom="416""#),
            "{width}x{height}: {document}"
        );
        assert!(
            document.contains(r#"data-count="36""#),
            "{width}x{height}: {document}"
        );
        assert!(
            document.contains(r#"data-metrics="1330/420/1330""#),
            "{width}x{height}: {document}"
        );
        assert!(
            response["execution"]["verification"].is_null(),
            "{width}x{height}: {response}"
        );
        let reads = report["measurementReads"]["reads"]
            .as_array()
            .expect("measurement reads");
        let first_scroll_height = reads
            .iter()
            .find(|read| read["api"] == "scrollHeight")
            .expect("scrollHeight read");
        assert_eq!(
            first_scroll_height["status"], "known",
            "{width}x{height}: {reads:?}"
        );
        assert_eq!(first_scroll_height["answer"], 1330, "{reads:?}");
        let first_client_height = reads
            .iter()
            .find(|read| read["api"] == "clientHeight")
            .expect("clientHeight read");
        assert_eq!(first_client_height["status"], "known", "{reads:?}");
        assert_eq!(first_client_height["answer"], 420, "{reads:?}");
        assert_eq!(
            report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
            "{width}x{height}: {reads:?}"
        );
    }
}

#[test]
fn nested_scrollports_keep_variable_height_virtualized_range_unexpanded() {
    let html = r#"<!doctype html><html><head><style>
body{margin:0}
main{position:absolute;inset:0}
.outer{position:absolute;left:12px;right:12px;top:0;height:600px;overflow:auto}
.before{height:120px}
.inner{height:260px;overflow:auto;font-size:14px;line-height:20px}
.sticky{position:sticky;top:0;height:28px;overflow:hidden}
.item{display:block;overflow:hidden;white-space:nowrap}
.gap{display:block}
.after{height:500px}
.control{position:absolute;left:12px;top:620px;height:150px;width:240px;overflow:auto}
.controlRow{height:20px;overflow:hidden;white-space:nowrap}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const total = 60;
const initialCount = 12;
const overscan = 500;
const host = document.querySelector('main');
const outer = host.appendChild(document.createElement('div'));
outer.className = 'outer';
const before = outer.appendChild(document.createElement('div'));
before.className = 'before';
const inner = outer.appendChild(document.createElement('div'));
inner.className = 'inner';
const sticky = inner.appendChild(document.createElement('div'));
sticky.className = 'sticky';
sticky.textContent = 'fixed header';
const content = inner.appendChild(document.createElement('article'));
const after = outer.appendChild(document.createElement('div'));
after.className = 'after';
function itemHeight(index) {
  return 18 + (index % 3) * 8;
}
function render(count) {
  content.textContent = '';
  for (let i = 0; i < count; i++) {
    if (i % 10 === 4) {
      const media = content.appendChild(document.createElement('canvas'));
      media.className = 'item replacement';
      media.style.display = 'block';
      media.style.width = '32px';
      media.style.height = itemHeight(i) + 'px';
      continue;
    }
    const row = content.appendChild(document.createElement('div'));
    row.className = 'item';
    row.style.height = itemHeight(i) + 'px';
    row.textContent = 'variable row ' + (i + 1);
  }
  if (count < total) {
    let remaining = 0;
    for (let i = count; i < total; i++) remaining += itemHeight(i);
    const gap = content.appendChild(document.createElement('div'));
    gap.className = 'gap';
    gap.style.height = remaining + 'px';
  }
}
function visibleContentBottom() {
  const rect = content.getBoundingClientRect();
  const win = content.ownerDocument.defaultView;
  let top = Math.max(0, rect.top);
  let bottom = Math.min(win.innerHeight, rect.bottom);
  for (let parent = content.parentElement; parent && parent !== document.body; parent = parent.parentElement) {
    const style = win.getComputedStyle(parent);
    if ((parent.scrollHeight > parent.clientHeight || parent.scrollWidth > parent.clientWidth) && style.overflow !== 'visible') {
      const parentRect = parent.getBoundingClientRect();
      top = Math.max(top, parentRect.top);
      bottom = Math.min(parent === content.parentElement ? win.innerHeight : bottom, parentRect.bottom);
    }
  }
  return Math.max(top, bottom) - rect.top;
}
render(initialCount);
const visibleBottom = visibleContentBottom();
let count = initialCount;
if (overscan < visibleBottom + 10) {
  let budget = visibleBottom + overscan;
  count = 0;
  while (count < total && budget > 0) {
    budget -= itemHeight(count);
    count++;
  }
  render(count);
}
const control = host.appendChild(document.createElement('div'));
control.className = 'control';
for (let i = 0; i < 10; i++) {
  const row = control.appendChild(document.createElement('div'));
  row.className = 'controlRow';
  row.textContent = 'control ' + (i + 1);
}
host.dataset.visibleBottom = String(visibleBottom);
host.dataset.count = String(count);
host.dataset.innerMetrics = [inner.scrollHeight, inner.clientHeight].join('/');
host.dataset.outerMetrics = [outer.scrollHeight, outer.clientHeight].join('/');
host.dataset.controlMetrics = [control.scrollHeight, control.clientHeight, control.childElementCount].join('/');
host.dataset.scrollPositions = [inner.scrollLeft, inner.scrollTop, outer.scrollLeft, outer.scrollTop].join('/');
host.dataset.overscan = String(overscan);
"#;
    for (width, height) in [(1440.0, 920.0), (768.0, 1024.0), (390.0, 844.0)] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, html, html, script, &[]);
        let path = root.join("report.json");
        let inputs = write_document_inputs_with_overlay_scrollbars(root);
        let (response, stderr) = run_document_app_expand_size(
            root,
            "index.html#document",
            width,
            height,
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
            "{width}x{height}: {stderr} {response}"
        );
        let report = report_json(&path);
        let document = report["html"].as_str().expect("document");
        assert!(
            document.contains(r#"data-scroll-positions="0/0/0/0""#),
            "{width}x{height}: {document}"
        );
        assert!(
            document.contains(r#"data-overscan="500""#),
            "{width}x{height}: {document}"
        );
        assert!(
            document.contains(r#"data-visible-bottom="232""#),
            "{width}x{height}: {document}"
        );
        assert!(
            document.contains(r#"data-count="12""#),
            "{width}x{height}: {document}"
        );
        assert!(document.contains("<canvas"), "{width}x{height}: {document}");
        assert!(
            response["execution"]["verification"].is_null(),
            "{width}x{height}: {response}"
        );
        assert!(
            document.contains(r#"data-inner-metrics="1588/260""#),
            "{width}x{height}: {document}"
        );
        assert!(
            document.contains(r#"data-outer-metrics="880/600""#),
            "{width}x{height}: {document}"
        );
        assert!(
            document.contains(r#"data-control-metrics="200/150/10""#),
            "{width}x{height}: {document}"
        );
        let reads = report["measurementReads"]["reads"]
            .as_array()
            .expect("measurement reads");
        let scroll_reads = reads
            .iter()
            .filter(|read| read["api"] == "scrollHeight")
            .collect::<Vec<_>>();
        assert!(
            scroll_reads.len() >= 3 && scroll_reads.iter().all(|read| read["status"] == "known"),
            "{width}x{height}: {scroll_reads:?}"
        );
        assert_eq!(scroll_reads[0]["answer"], 1588, "{scroll_reads:?}");
        assert!(
            scroll_reads
                .iter()
                .any(|read| read["answer"] == 880 && read["status"] == "known"),
            "{scroll_reads:?}"
        );
        assert!(
            scroll_reads
                .iter()
                .any(|read| read["answer"] == 200 && read["status"] == "known"),
            "{scroll_reads:?}"
        );
        assert_eq!(
            report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
            "{width}x{height}: {reads:?}"
        );
    }
}

#[test]
fn incomplete_scrollport_size_keeps_virtualized_measurement_explicitly_unproven() {
    let html = r#"<!doctype html><html><head><style>
body{margin:0}
main{width:300px}
.port{height:100px;overflow:auto}
.row{white-space:pre-wrap}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const host = document.querySelector('main');
const port = host.appendChild(document.createElement('div'));
port.className = 'port';
const content = port.appendChild(document.createElement('article'));
for (let i = 0; i < 20; i++) {
  const row = content.appendChild(document.createElement('div'));
  row.className = 'row';
  row.textContent = 'wrapping row ' + (i + 1) + ' with enough inline text to make the line count depend on the inline size';
}
host.dataset.metrics = [port.clientHeight, port.scrollHeight].join('/');
"#;
    for (width, height) in [(1440.0, 920.0), (768.0, 1024.0), (390.0, 844.0)] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, html, html, script, &[]);
        let path = root.join("report.json");
        let inputs = write_document_inputs_with_overlay_scrollbars(root);
        let (response, stderr) = run_document_app_expand_size(
            root,
            "index.html#document",
            width,
            height,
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
            "{width}x{height}: {stderr} {response}"
        );
        let report = report_json(&path);
        assert!(
            report["html"]
                .as_str()
                .is_some_and(|document| document.contains(r#"data-metrics="100/NaN""#)),
            "{width}x{height}: {}",
            report["html"]
        );
        assert_eq!(
            response["execution"]["verification"]["status"], "unverified",
            "{width}x{height}: {response}"
        );
        assert_eq!(
            response["execution"]["verification"]["reason"], "layout-read-unknown",
            "{width}x{height}: {response}"
        );
        let reads = report["measurementReads"]["reads"]
            .as_array()
            .expect("measurement reads");
        let client_height = reads
            .iter()
            .find(|read| read["api"] == "clientHeight")
            .expect("client height read");
        assert_eq!(client_height["status"], "known", "{client_height:?}");
        assert_eq!(client_height["answer"], 100, "{client_height:?}");
        let scroll_height = reads
            .iter()
            .find(|read| read["api"] == "scrollHeight")
            .expect("scroll height read");
        assert_eq!(scroll_height["status"], "unknown", "{scroll_height:?}");
        assert!(scroll_height["answer"].is_null(), "{scroll_height:?}");
        assert!(
            report["measurementReads"]["nonFiniteAnswers"]["count"].as_u64() >= Some(1),
            "{report}"
        );
    }
}
