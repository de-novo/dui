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
fn read_is_not_a_write() {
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
    assert_eq!(count(&out, "HTMLElement.spellcheck"), 0);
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
fn a_missing_api_is_named_when_the_page_uses_it_and_not_when_it_asks() {
    let out = run_timer_fixture(
        r#"
    if (typeof AudioContext !== 'undefined') new AudioContext();
    window.RTCPeerConnection && new RTCPeerConnection();
    window.MediaRecorder?.isTypeSupported('video/webm');
    try { new Notification('hello'); } catch {}
    try { window.SpeechSynthesisUtterance('hello'); } catch {}
  "#,
    );
    for name in ["AudioContext", "RTCPeerConnection", "MediaRecorder"] {
        assert_eq!(count(&out, name), 1, "{name} was asked for");
    }
    let used = out["usedMissingApis"].as_array().expect("used APIs");
    let names: Vec<_> = used.iter().map(|used| used["name"].as_str()).collect();
    assert_eq!(
        names,
        [Some("Notification"), Some("SpeechSynthesisUtterance")]
    );
    // The place that used it, without the folder of the computer.
    let by = used[0]["by"].as_str().expect("a place");
    assert!(!by.contains('/') && by.split(':').count() == 3, "{by}");
}
