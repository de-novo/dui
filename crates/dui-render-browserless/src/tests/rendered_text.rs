//! Verify live child node structure separately from serialized HTML.
use super::run_timer_fixture;
use serde_json::Value;
const HARNESS: &str = r#"
  function structure(host) {
    return [...host.childNodes].map((node) =>
      node.nodeType === 3 ? 'text:' + node.data : node.localName).join('|');
  }
  function report(id, value) {
    const out = document.createElement('output');
    out.id = id;
    out.textContent = value;
    document.body.appendChild(out);
  }
"#;
#[track_caller]
fn check(script: &str, expected: &[&str]) -> Value {
    let out = run_timer_fixture(&format!("{HARNESS}{script}"));
    let html = out["html"].as_str().expect("serialized page");
    for value in expected {
        assert!(html.contains(value), "{html} {}", out["errors"]);
    }
    out
}

#[test]
fn replace_all() {
    let out = check(
        r#"
    const host = document.createElement('div');
    const bold = document.createElement('b');
    bold.textContent = 'old';
    host.appendChild(bold);
    host.appendChild(document.createTextNode('tail'));
    document.body.appendChild(host);
    host.innerText = 'replacement';
    report('result', structure(host));
  "#,
        &[r#"<output id="result">text:replacement</output>"#],
    );
    assert_eq!(out["settled"], true);
}

#[test]
fn line_endings() {
    check(
        r#"
    const host = document.createElement('div');
    document.body.appendChild(host);
    host.innerText = 'alpha\nbeta\r\ngamma\rdelta';
    report('result', structure(host));
  "#,
        &[r#"<output id="result">text:alpha|br|text:beta|br|text:gamma|br|text:delta</output>"#],
    );
}

#[test]
fn adjacent_breaks_and_empty_runs() {
    check(
        r#"
    const host = document.createElement('div');
    document.body.appendChild(host);
    host.innerText = '\n\n';
    report('result', structure(host) || 'empty');
    host.innerText = '';
    report('cleared', structure(host) || 'empty');
  "#,
        &[
            r#"<output id="result">br|br</output>"#,
            r#"<output id="cleared">empty</output>"#,
        ],
    );
}

#[test]
fn legacy_null() {
    check(
        r#"
    const host = document.createElement('div');
    host.textContent = 'old';
    document.body.appendChild(host);
    host.innerText = null;
    report('result', structure(host) || 'empty');
  "#,
        &[r#"<output id="result">empty</output>"#],
    );
}

#[test]
fn outer_merges_both_neighbors() {
    check(
        r#"
    const host = document.createElement('div');
    host.appendChild(document.createTextNode('before'));
    const target = document.createElement('span');
    target.textContent = 'old';
    host.appendChild(target);
    host.appendChild(document.createTextNode('after'));
    document.body.appendChild(host);
    target.outerText = 'mid\nlines';
    report('result', structure(host));
    report('gone', String(!target.parentNode && !host.contains(target)));
  "#,
        &[
            r#"<output id="result">text:beforemid|br|text:linesafter</output>"#,
            r#"<output id="gone">true</output>"#,
        ],
    );
}

#[test]
fn outer_empty_text_node() {
    check(
        r#"
    const host = document.createElement('div');
    const target = document.createElement('span');
    target.textContent = 'old';
    host.appendChild(target);
    document.body.appendChild(host);
    target.outerText = '';
    report('result', host.childNodes.length + ':' + structure(host));
  "#,
        &[r#"<output id="result">1:text:</output>"#],
    );
}

#[test]
fn outer_requires_parent() {
    check(
        r#"
    const target = document.createElement('span');
    let name = 'no throw';
    try {
      target.outerText = 'x';
    } catch (error) {
      name = error.name;
    }
    report('result', name);
  "#,
        &[r#"<output id="result">NoModificationAllowedError</output>"#],
    );
}

#[test]
fn detached_descendant_text() {
    check(
        r#"
    const detached = document.createElement('div');
    const inner = document.createElement('span');
    inner.textContent = 'inside';
    detached.appendChild(document.createTextNode('a'));
    detached.appendChild(inner);
    detached.appendChild(document.createElement('br'));
    detached.appendChild(document.createTextNode('b'));
    report('result', detached.innerText);
    report('outer', (() => { const o = document.createElement('div'); o.textContent = 'xy'; return o.outerText; })());
  "#,
        &[
            r#"<output id="result">ainsideb</output>"#,
            r#"<output id="outer">xy</output>"#,
        ],
    );
}

#[test]
fn connected_without_children() {
    check(
        r#"
    const host = document.createElement('div');
    document.body.appendChild(host);
    report('result', JSON.stringify(host.innerText));
  "#,
        &[r#"<output id="result">""</output>"#],
    );
}

#[test]
fn connected_requires_measurement() {
    let out = check(
        r#"
    const host = document.createElement('div');
    host.textContent = 'visible text';
    document.body.appendChild(host);
    report('result', JSON.stringify(host.innerText));
  "#,
        &[r#"<output id="result">""</output>"#],
    );
    let evidence = &out["measurementReads"];
    let mut reads = evidence["reads"]
        .as_array()
        .expect("reads")
        .iter()
        .filter(|r| r["api"] == "innerText")
        .peekable();
    assert!(reads.peek().is_some());
    for read in reads {
        assert_eq!(read["status"], "unknown");
        assert!(
            read["pendingReason"]
                .as_str()
                .is_some_and(|s| !s.is_empty())
        );
    }
    assert!(
        evidence["nonFiniteAnswers"]["apis"]["innerText"]
            .as_u64()
            .is_some_and(|n| n > 0)
    );
}

#[test]
fn a_nested_fragment_does_not_overwrite_the_outer_plan() {
    check(
        r#"
    const outer = document.createElement('div');
    const inner = document.createElement('div');
    const append = DocumentFragment.prototype.appendChild;
    DocumentFragment.prototype.appendChild = function (node) {
      DocumentFragment.prototype.appendChild = append;
      inner.innerText = 'nested\ntext';
      return append.call(this, node);
    };
    outer.innerText = 'a\r\nb\rc\n';
    report('outer', structure(outer));
    report('inner', structure(inner));
    "#,
        &[
            r#"<output id="outer">text:a|br|text:b|br|text:c|br</output>"#,
            r#"<output id="inner">text:nested|br|text:text</output>"#,
        ],
    );
}

#[test]
fn fragment_offsets_preserve_surrogates() {
    check(
        r#"
    const node = document.createElement('span');
    node.innerText = '\ud800\r\n\udc00';
    report('codes', [node.firstChild.data.charCodeAt(0), node.childNodes[1].localName,
      node.lastChild.data.charCodeAt(0)].join('|'));
    "#,
        &[r#"<output id="codes">55296|br|56320</output>"#],
    );
}

#[test]
fn empty_and_detached_getters_do_not_read_the_window() {
    check(
        r#"
        const empty = document.body.appendChild(document.createElement('p'));
        const detached = document.createElement('p');
        detached.textContent = 'kept';
        const values = [];
        Object.defineProperty(document, 'defaultView', {
          configurable: true, get() { throw new Error('unexpected window read'); }
        });
        try {
          for (const key of ['innerText', 'outerText']) values.push(empty[key], detached[key]);
        } finally { delete document.defaultView; }
        report('values', values.join('|'));
        "#,
        &[r#"<output id="values">|kept||kept</output>"#],
    );
}
