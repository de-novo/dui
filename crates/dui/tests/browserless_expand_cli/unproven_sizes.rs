//! The note that a page may show less or too much because a size or a place is not proven. dui
//! proves no size inside `content-visibility: auto`, which stands for any gap in the proofs.

use crate::document_fixture::{run_document_app_expand, write_document_app_fixture};
use crate::expanded::expanded_model;

/// The note of a page with `css` and `main`, on which `script` ran.
fn note(css: &str, main: &str, script: &str) -> Option<String> {
    let html = format!(
        r#"<!doctype html><html><head><style>body{{margin:0}}{css}</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#
    );
    let script = format!("document.querySelector('main').innerHTML = `{main}`;\n{script}");
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, &html, &html, &script, &[]);
    let out = root.join("expanded.json");
    let (response, stderr) = run_document_app_expand(root, "index.html#document", &out, &[]);
    let status = &response["execution"]["status"];
    assert_eq!(status, "executed", "{stderr} {response}");
    let model = expanded_model(&out);
    let notes = model["diagnostics"].as_array().into_iter().flatten();
    let mut notes = notes.filter(|note| note["code"] == "unproven-size");
    let message = notes.next().map(|note| {
        assert!(note["location"].is_null());
        note["message"].as_str().expect("message").to_owned()
    });
    assert!(notes.next().is_none(), "one note for the page");
    message
}

const UNPROVEN: &str = "content-visibility:auto";

#[test]
fn checking_an_open_query_keeps_the_proven_width_of_its_neighbor() {
    let page = |least: u32| {
        let css = format!(
            ".box{{container-type:inline-size;width:500px}}.open{{{UNPROVEN}}}
             @container (min-width:300px){{.known{{display:none}}}}
             @container (min-width:{least}px){{.candidate{{display:none}}}}"
        );
        note(
            &css,
            r#"<div class="box"><p class="known">Hidden</p></div>
               <div class="box open"><p class="candidate">Page 1</p></div>"#,
            "",
        )
    };
    assert_eq!(page(600), None, "the proven rule still hides its paragraph");
    assert!(page(300).is_some(), "the candidate changes the picture");
}

#[test]
fn an_undecided_container_query_is_told_when_it_leaves_a_style_open() {
    let page_from = |least: u32, width: &str, rule: &str| {
        let css = format!(
            ".box{{container-type:inline-size;width:500px;{width}}}@container (min-width:{least}px){{{rule}}}"
        );
        note(
            &css,
            r#"<div class="box"><p class="twin">Page 1</p></div>"#,
            "",
        )
    };
    let page = |width: &str, rule: &str| page_from(300, width, rule);
    let hides = ".twin{display:none}";
    let told = page(UNPROVEN, hides).expect("a note");
    assert!(
        told.contains("The width of a container is not proven"),
        "{told}"
    );
    assert!(told.contains("(1 element(s))"), "{told}");
    assert_eq!(page("", hides), None, "the width is proven");
    assert_eq!(
        page(UNPROVEN, ".other{display:none}"),
        None,
        "no element has the rule"
    );
    // The box is drawn 500px wide, so that the picture without this rule is the right one.
    assert_eq!(page_from(600, UNPROVEN, hides), None, "the rule is off");
    assert!(
        page_from(600, UNPROVEN, ".twin{color:red}").is_some(),
        "a color moves no box"
    );
}

#[test]
fn an_observer_without_an_answer_is_told_when_its_element_may_be_transparent() {
    let page = |css: &str| {
        let css = format!(".around{{height:200px;{css}}} .block{{height:20px}}");
        note(
            &css,
            r#"<div class="around"><p class="block">Our picture</p></div>"#,
            "const block = document.querySelector('.block');
new IntersectionObserver(([entry]) => {
  if (entry.isIntersecting) block.classList.add('seen');
}).observe(block);",
        )
    };
    let fades = "} .block{opacity:0} .block.seen{opacity:1";
    let told = page(&format!("{UNPROVEN}{fades}")).expect("a note");
    assert!(told.contains("came into view is not proven"), "{told}");
    assert_eq!(page(UNPROVEN), None, "it is visible either way");
    assert_eq!(page(fades), None, "the observer reported it");
}

#[test]
fn an_element_that_stayed_empty_without_its_size_is_told() {
    let page = |css: &str, content: &str| {
        let css = format!(".chart{{width:300px;height:100px;{css}}}");
        let chart = format!(r#"<div class="chart">{content}</div>"#);
        note(
            &css,
            &chart,
            "const chart = document.querySelector('.chart');
const { width } = chart.getBoundingClientRect();
if (width > 0) chart.insertAdjacentHTML('beforeend', '<p>Sales</p>');",
        )
    };
    let told = page(UNPROVEN, "").expect("a note");
    assert!(told.contains("got no proven size"), "{told}");
    assert_eq!(page("", ""), None, "the size is proven");
    assert_eq!(page(UNPROVEN, "<p>No data</p>"), None, "something is drawn");
    // Empty in any browser: a mount point, a hidden box and one that is not displayed.
    for empty in ["height:0", "visibility:hidden", "display:none"] {
        assert_eq!(page(&format!("{UNPROVEN};{empty}"), ""), None, "{empty}");
    }
    let spacer = ".spacer{height:100px;content-visibility:auto}";
    assert_eq!(
        note(spacer, r#"<div class="spacer"></div>"#, ""),
        None,
        "nobody asked"
    );
}
