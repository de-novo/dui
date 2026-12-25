//! What a late timer changed is published as it stands, and answers no script that asked earlier.

use crate::expanded::{expanded_element_by_id, expanded_root, report_json, style_entries};
use crate::fixture::{run_execute_with_report, write_fixture};
use crate::runtime_fixture::runtime_style_script;
use serde_json::Value;

/// A page with a bar that a script measures at once and that a timer makes wider later.
struct Page {
    root: Value,
    report: Value,
}

impl Page {
    fn of(css: &str) -> Self {
        let script = runtime_style_script(&format!(
            "const sheet = document.createElement('style');
             sheet.textContent = `{css}`;
             document.head.append(sheet);
             const outer = document.createElement('section');
             outer.className = 'outer';
             outer.innerHTML = '<div id=\"bar\"><b id=\"in-bar\">in</b></div><p id=\"beside\">beside</p>';
             window.__duiTarget = outer;
             const bar = outer.querySelector('#bar');
             bar.style.width = '120px';
             setTimeout(() => {{ outer.title = 'asked ' + bar.getBoundingClientRect().width; }}, 0);
             setTimeout(() => {{ bar.style.width = '300px'; }}, 3000);"
        ));
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(directory.path(), &script);
        let out = directory.path().join("late.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(response["execution"]["status"], "executed", "{stderr}");
        Self {
            root: expanded_root(&out, "src/routes/login.tsx#LoginCard"),
            report: report_json(&report),
        }
    }

    fn value(&self, id: &str, property: &str) -> Value {
        let element = expanded_element_by_id(&self.root, id).expect("element");
        let entries = style_entries(element, property);
        entries.last().expect("a declaration")["value"].clone()
    }

    fn assert_published_as_it_stands(&self) {
        assert_eq!(self.report["timeStates"]["shown"], "last-change");
        let page = self.root.to_string();
        assert!(!page.contains("time-dependent"), "{page}");
        let width = self.value("bar", "width");
        assert_eq!(width["value"].as_f64(), Some(300.0), "{width}");
    }

    fn assert_the_size_stays_unknown(&self) {
        let reads = self.report["measurementReads"]["reads"].as_array();
        let rectangle = reads.and_then(|reads| {
            let mut reads = reads.iter();
            reads.find(|read| read["api"] == "getBoundingClientRect")
        });
        let rectangle = rectangle.expect("the script measured the bar");
        assert_eq!(rectangle["status"], "unknown", "{rectangle}");
    }
}

#[test]
fn the_last_size_of_a_changed_element_answers_no_earlier_question() {
    let page = Page::of("#bar{height:10px;color:#010203}");
    page.assert_published_as_it_stands();
    page.assert_the_size_stays_unknown();
}

#[test]
fn a_container_beside_a_changed_element_keeps_its_size() {
    let page = Page::of(
        "#beside{container-type:inline-size;width:300px}
         .outer{container-type:inline-size;width:340px}
         #in-bar{color:#010203}
         @container (min-width:320px){#in-bar{color:#ff0000}}",
    );
    page.assert_published_as_it_stands();
    page.assert_the_size_stays_unknown();
    assert_eq!(page.value("in-bar", "color")["value"], "#ff0000");
}

#[test]
fn a_changed_container_is_published_with_its_last_size() {
    let page = Page::of(
        "#bar{container-type:inline-size}
         #in-bar{color:#010203}
         @container (min-width:250px){#in-bar{color:#ff0000}}",
    );
    page.assert_published_as_it_stands();
    page.assert_the_size_stays_unknown();
    assert_eq!(page.value("in-bar", "color")["value"], "#ff0000");
}
