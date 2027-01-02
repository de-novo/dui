//! Keep missing writes distinct from the host's own initialization.
use super::run_timer_fixture;
use serde_json::Value;
fn count(out: &Value, name: &str) -> usize {
    out["missingBrowserApis"]
        .as_array()
        .expect("missing API evidence")
        .iter()
        .filter(|n| n.as_str() == Some(name))
        .count()
}

#[test]
fn missing_write() {
    let out = run_timer_fixture(
        r#"
    const span = document.createElement('span');
    document.body.appendChild(span);
    span.spellcheck = true;
  "#,
    );
    assert_eq!(out["settled"], true);
    assert_eq!(count(&out, "HTMLElement.spellcheck"), 1);
}

#[test]
fn implemented_members() {
    let out = run_timer_fixture(
        r#"
    const span = document.createElement('span');
    document.body.appendChild(span);
    span.innerText = 'implemented now';
    span.accessKey = 'k';
    span.title = 'reflected';
    span.offsetWidth;
    span.offsetWidth = 5;
    span.hidden = true;
    span.inert = true;
  "#,
    );
    for field in [
        "HTMLElement.innerText",
        "HTMLElement.accessKey",
        "HTMLElement.title",
        "HTMLElement.offsetWidth",
        "HTMLElement.hidden",
        "HTMLElement.inert",
    ] {
        assert_eq!(count(&out, field), 0, "{field}");
    }
}

#[test]
fn declaring_interface() {
    let out = run_timer_fixture(
        r#"
    const image = document.createElement('img');
    document.body.appendChild(image);
    image.fetchPriority = 'high';
  "#,
    );
    assert_eq!(count(&out, "HTMLImageElement.fetchPriority"), 1);
}

#[test]
fn missing_reads_keep_their_value() {
    let out = run_timer_fixture(
        r#"
    const span = document.createElement('span');
    document.body.appendChild(span);
    const out = document.createElement('output');
    out.id = 'read-result';
    out.textContent = String(span.spellcheck) + ':' + ('spellcheck' in span);
    document.body.appendChild(out);
  "#,
    );
    assert_eq!(count(&out, "HTMLElement.spellcheck"), 1);
    assert!(
        out["html"]
            .as_str()
            .expect("html")
            .contains(r#"<output id="read-result">undefined:true</output>"#)
    );
}

#[test]
fn deduplicated_across_instances() {
    let out = run_timer_fixture(
        r#"
    const span = document.createElement('span');
    const div = document.createElement('div');
    document.body.append(span, div);
    span.spellcheck = true;
    div.spellcheck = false;
    span.spellcheck = true;
  "#,
    );
    assert_eq!(count(&out, "HTMLElement.spellcheck"), 1);
}

#[test]
fn readonly_state() {
    let out = run_timer_fixture(
        r#"
    const span = document.createElement('span');
    document.body.appendChild(span);
    const observer = new IntersectionObserver(() => {}, { root: span, threshold: 0.5 });
    observer.observe(span);
    const out = document.createElement('output');
    out.id = 'io-result';
    out.textContent = (observer.root === span) + ':' + observer.rootMargin + ':' + observer.thresholds.length;
    document.body.appendChild(out);
  "#,
    );
    assert_eq!(out["settled"], true);
    for field in [
        "IntersectionObserver.root",
        "IntersectionObserver.rootMargin",
        "IntersectionObserver.thresholds",
    ] {
        assert_eq!(count(&out, field), 0, "{field}");
    }
    assert!(
        out["html"]
            .as_str()
            .expect("html")
            .contains(r#"<output id="io-result">true:0px 0px 0px 0px:1</output>"#)
    );
}

#[test]
fn own_property_after_write() {
    let out = run_timer_fixture(
        r#"
    const span = document.createElement('span');
    document.body.appendChild(span);
    span.spellcheck = true;
    span.spellcheck = false;
    const out = document.createElement('output');
    out.id = 'write-result';
    out.textContent = String(span.spellcheck) + ':' + Object.prototype.hasOwnProperty.call(span, 'spellcheck');
    document.body.appendChild(out);
  "#,
    );
    assert_eq!(count(&out, "HTMLElement.spellcheck"), 1);
    assert!(
        out["html"]
            .as_str()
            .expect("html")
            .contains(r#"<output id="write-result">false:true</output>"#)
    );
}

#[test]
fn missing_read_and_own_value() {
    let out = run_timer_fixture(
        r#"
        const box = document.createElement("div");
        box.setAttribute("contenteditable", "true");
        box.textContent = String(box.contentEditable);
        box.spellcheck = false;
        box.append(":" + box.spellcheck);
        document.body.append(box);
        "#,
    );
    assert_eq!(count(&out, "HTMLElement.contentEditable"), 1);
    assert_eq!(count(&out, "HTMLElement.spellcheck"), 1);
    assert!(
        out["html"]
            .as_str()
            .expect("document")
            .contains(">undefined:false</div>")
    );
}
