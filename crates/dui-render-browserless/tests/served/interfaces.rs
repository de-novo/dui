//! The rules of the standards for AnimationEvent, TextEvent and History.scrollRestoration.
use super::{Value, json, open};

/// What `script` returns in a served page. It may await. Nothing in `present` may be missing.
#[track_caller]
fn answers(script: &str, present: &[&str]) -> Value {
    let page = format!(
        "<!doctype html><pre></pre><script>
    const failure = (run) => {{ try {{ run(); return 'none'; }} catch (error) {{ return error.name; }} }};
    (async () => {{ document.querySelector('pre').textContent = JSON.stringify(await (async () => {{ {script} }})()); }})();
  </script>"
    );
    let (report, _) = open(&page, &[], None);
    for name in present {
        let missing = report["missingBrowserApis"].as_array();
        assert!(
            missing.is_none_or(|missing| !missing.contains(&json!(name))),
            "{name}: {missing:?}"
        );
    }
    let html = report["html"].as_str().expect("html");
    let (_, rest) = html.split_once("<pre>").expect("answers");
    let (text, _) = rest.split_once("</pre>").expect("answers");
    serde_json::from_str(text).expect("JSON of the page")
}

#[test]
fn an_animation_event_says_which_animation_it_belongs_to() {
    let said = answers(
        "const event = new AnimationEvent('animationend', { animationName: 'turn', elapsedTime: 1.5, bubbles: true });
     const plain = new AnimationEvent('x');
     let heard; document.body.addEventListener('animationend', (seen) => { heard = seen === event; });
     document.querySelector('pre').dispatchEvent(event);
     return [event.animationName, event.elapsedTime, event.pseudoElement, heard, event instanceof Event,
       plain.animationName, plain.elapsedTime, plain.bubbles, AnimationEvent.name,
       failure(() => new AnimationEvent('x', { elapsedTime: NaN }))];",
        &["AnimationEvent"],
    );
    assert_eq!(
        said,
        json!([
            "turn",
            1.5,
            "",
            true,
            true,
            "",
            0,
            false,
            "AnimationEvent",
            "TypeError"
        ])
    );
}

#[test]
fn a_text_event_comes_from_create_event_and_is_filled_by_init_text_event() {
    let said = answers(
        "const event = document.createEvent('textevent');
     const early = failure(() => document.dispatchEvent(event));
     event.initTextEvent('textInput', true, true, window, 'typed');
     let during; document.addEventListener('textInput', (seen) => { seen.initTextEvent('other', false, false, null, 'no'); during = seen.data; });
     document.dispatchEvent(event);
     return [event instanceof TextEvent, event instanceof UIEvent, early, event.type, during, event.cancelable,
       failure(() => new TextEvent('x')), document.createEvent('Event') instanceof TextEvent];",
        &["TextEvent"],
    );
    assert_eq!(
        said,
        json!([
            true,
            true,
            "InvalidStateError",
            "textInput",
            "typed",
            true,
            "TypeError",
            false
        ])
    );
}

#[test]
fn scroll_restoration_belongs_to_the_entry_of_the_history() {
    let said = answers(
        "const seen = [history.scrollRestoration];
     history.scrollRestoration = 'manual'; history.scrollRestoration = 'sometimes'; seen.push(history.scrollRestoration);
     history.pushState(null, '', '#next'); seen.push(history.scrollRestoration);
     history.scrollRestoration = 'auto'; history.back();
     await new Promise((done) => addEventListener('popstate', done, { once: true }));
     seen.push(history.scrollRestoration); return seen;",
        &[],
    );
    assert_eq!(said, json!(["auto", "manual", "manual", "manual"]));
}

#[test]
fn webkit_css_matrix_is_another_name_of_dom_matrix() {
    assert_eq!(
        answers("return [WebKitCSSMatrix === DOMMatrix];", &[]),
        json!([true])
    );
}
