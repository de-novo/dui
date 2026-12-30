//! Computed styles, style rules and `matchMedia` agree about the window and its media.
use super::evaluate;
use serde_json::{Value, json};

/// `computed(css, property)` gives the value on a paragraph with that style; `both(query)` asks
/// `matchMedia` and a rule of a style sheet.
const HELPERS: &str = "
  const sheet = document.head.appendChild(document.createElement('style'));
  const paragraph = document.body.appendChild(document.createElement('p'));
  const computed = (css, property) => { paragraph.style.cssText = css; return getComputedStyle(paragraph).getPropertyValue(property); };
  const both = (query) => {
    sheet.textContent = 'p { z-index: 1 } @media ' + query + ' { p { z-index: 2 } }';
    return [matchMedia(query).matches, getComputedStyle(paragraph).zIndex === '2'];
  };";

/// The window of a run is 1440 by 920 unless it is told otherwise.
#[track_caller]
fn measure(script: &str, state: Value) -> Value {
    evaluate(&format!("{HELPERS} {script}"), state, None)
}

/// One answer for `matchMedia` and the same one for a rule.
fn twice(answers: impl IntoIterator<Item = bool>) -> Value {
    answers.into_iter().map(|answer| [answer, answer]).collect()
}

#[test]
fn lengths_of_the_window_are_computed_for_this_window() {
    let (lengths, expected): (Vec<_>, Vec<_>) = [
        ("50vw", "720px"),
        ("50dvw", "720px"),
        ("50svw", "720px"),
        ("50lvw", "720px"),
        ("50vi", "720px"),
        ("10vh", "92px"),
        ("10dvh", "92px"),
        ("10vb", "92px"),
        ("10vmin", "92px"),
        ("10vmax", "144px"),
        ("calc(100vw - 40px)", "1400px"),
        ("min(100vw, 2000px)", "1440px"),
        ("clamp(1rem, 5vw, 4rem)", "64px"),
    ]
    .into_iter()
    .unzip();
    let script = format!(
        "return {}.map((width) => computed('width:' + width, 'width'));",
        json!(lengths)
    );
    assert_eq!(measure(&script, json!({})), json!(expected));
}

#[test]
fn a_rule_and_match_media_give_one_answer_to_a_query() {
    let queries = [
        ("(min-width: 1200px)", true),
        ("(max-width: 1024px)", false),
        ("(min-width: 80em)", true),
        ("(min-width: 100em)", false),
        ("(width >= 1440px)", true),
        ("(600px < width < 1440px)", false),
        ("(height: 920px)", true),
        ("(min-width: calc(1000px + 27.5rem))", true),
        ("(orientation: landscape)", true),
        ("(min-aspect-ratio: 16/9)", false),
        ("(device-width: 1440px)", true),
        ("(resolution: 1dppx)", true),
        ("(-webkit-min-device-pixel-ratio: 2)", false),
        ("(hover) and (pointer: fine)", true),
        ("(any-pointer: coarse)", false),
        ("(prefers-reduced-motion)", false),
        ("(prefers-color-scheme: light)", true),
        ("not all and (min-width: 1200px)", false),
        ("print, (min-width: 1200px)", true),
        ("print", false),
        ("(unknown-feature: 1)", false),
    ];
    let script = format!(
        "return {}.map((query) => [query, ...both(query)]);",
        json!(queries.map(|(query, _)| query))
    );
    assert_eq!(
        measure(&script, json!({})),
        json!(queries.map(|(query, matches)| json!([query, matches, matches])))
    );
}

#[test]
fn the_selected_media_are_answered_in_both_and_the_query_stays_as_written() {
    let media = json!({
        "prefers-color-scheme": "dark",
        "forced-colors": "active",
        "prefers-contrast": "more",
        "hover": "none",
        "pointer": "coarse",
        "prefers-reduced-motion": "reduce",
    });
    let queries = [
        ("(prefers-color-scheme: dark)", true),
        ("(prefers-color-scheme: light)", false),
        ("(forced-colors: active)", true),
        ("(forced-colors)", true),
        ("(prefers-contrast: more)", true),
        ("(hover: none)", true),
        ("(hover)", false),
        ("(any-hover: hover)", false),
        ("(pointer: coarse)", true),
        ("(prefers-reduced-motion: reduce)", true),
        ("not (hover)", true),
    ];
    let script = format!(
        "const answers = {}.map(both);
    sheet.textContent = '@media (hover: hover) and (min-width: 10px) {{ p {{ top: 0 }} }}';
    const [rule] = sheet.sheet.cssRules;
    rule.media.appendMedium('print'); rule.media.deleteMedium('print');
    return {{ answers, text: [rule.media.mediaText, rule.media.length, rule.media.item(0)] }};",
        json!(queries.map(|(query, _)| query))
    );
    let query = "(hover: hover) and (min-width: 10px)";
    assert_eq!(
        measure(&script, json!({"media": media})),
        json!({
            "answers": twice(queries.map(|(_, matches)| matches)),
            "text": [query, 1, query],
        })
    );
}

#[test]
fn the_preferred_color_scheme_decides_where_the_page_supports_both() {
    let script = "
    const pair = 'color: light-dark(rgb(1, 1, 1), rgb(2, 2, 2));';
    return ['', 'color-scheme: light dark;', 'color-scheme: dark;', 'color-scheme: light;'].map((scheme) => computed(scheme + pair, 'color'));";
    let (light, dark) = ("rgb(1, 1, 1)", "rgb(2, 2, 2)");
    assert_eq!(
        measure(script, json!({})),
        json!([light, light, dark, light])
    );
    assert_eq!(
        measure(script, json!({"media": {"prefers-color-scheme": "dark"}})),
        json!([light, dark, dark, light])
    );
}

#[test]
fn a_frame_has_the_size_of_its_element_and_the_document_around_it_keeps_its_own() {
    let boxes = json!({"/html[1]/body[1]/iframe[1]": {
        "x": 0, "y": 0, "width": 304, "height": 154, "clientWidth": 300, "clientHeight": 150,
    }});
    let script = format!(
        "{HELPERS}
    const frame = document.body.appendChild(document.createElement('iframe')).contentWindow;
    frame.document.head.innerHTML = '<style>p {{ width: 50vw; z-index: 1 }} @media (max-width: 300px) {{ p {{ z-index: 2 }} }}</style>';
    const inner = frame.document.body.appendChild(frame.document.createElement('p'));
    const style = frame.getComputedStyle(inner);
    return [style.width, style.zIndex, computed('width: 50vw', 'width')];"
    );
    assert_eq!(
        evaluate(&script, json!({}), Some(&boxes)),
        json!(["150px", "2", "720px"])
    );
}

#[test]
fn host_answers_and_standalone_keywords_select_the_same_rules_and_script_branches() {
    let media = json!({
        "prefers-color-scheme": "dark",
        "prefers-contrast": "custom",
        "forced-colors": "active",
        "prefers-reduced-motion": "no-preference",
        "pointer": "coarse",
        "hover": "none",
    });
    let answers = [
        ("prefers-color-scheme", "dark", true),
        ("prefers-contrast", "custom", true),
        ("forced-colors", "active", true),
        ("prefers-reduced-motion", "no-preference", false),
        ("pointer", "coarse", true),
        ("any-pointer", "coarse", true),
        ("hover", "none", false),
        ("any-hover", "none", false),
    ];
    let mut queries = Vec::new();
    for (name, keyword, bare) in answers {
        queries.extend([
            (format!("({name})"), bare),
            (format!("({name}: {keyword})"), true),
            (format!("not ({name})"), !bare),
        ]);
    }
    queries.extend(
        [
            ("(any-hover: hover)", false),
            ("(any-pointer: fine)", false),
            ("(prefers-contrast: more)", false),
            ("(pointer: coarse) and (min-width: 900px)", true),
            ("(prefers-color-scheme: light), (max-width: 40px)", false),
            ("(unknown-feature: fast)", false),
        ]
        .map(|(query, matches)| (query.to_owned(), matches)),
    );
    let (queries, expected): (Vec<_>, Vec<_>) = queries.into_iter().unzip();
    let script = format!(
        r#"return [{}.map(both), computed("color-scheme: light dark; color: light-dark(red, blue)", "color")];"#,
        json!(queries)
    );
    let host: Value = answers
        .iter()
        .map(|(name, keyword, bare)| {
            (
                (*name).to_owned(),
                json!({"keyword": keyword, "bare": bare}),
            )
        })
        .collect::<serde_json::Map<_, _>>()
        .into();
    let expected = json!([twice(expected), "rgb(0, 0, 255)"]);
    assert_eq!(measure(&script, json!({"media": media})), expected);
    // Conflicting old keywords expose any path still computing from the bootstrap copy.
    let state = json!({"media": {"pointer": "fine", "hover": "hover"}, "_duiMediaAnswers": host});
    assert_eq!(measure(&script, state), expected);
}

#[test]
fn missing_or_incomplete_answers_leave_the_engines_own_conditions_intact() {
    let script = r#"return ["(width: 1440px)", "(height: 920px)", "(unknown-feature: fast)",
            "(hover)", "(pointer: fine)", "(prefers-color-scheme: light)"].map(both);"#;
    let state = json!({
        "media": {"pointer": "none", "hover": "none", "prefers-color-scheme": "dark"},
        "_duiMediaAnswers": {"width": {"bare": false}, "height": {"keyword": "off"}},
    });
    assert_eq!(
        measure(script, state),
        measure(script, json!({"_duiMediaAnswers": {}}))
    );
}

#[test]
fn a_walk_asks_a_filter_that_is_a_function_or_an_object() {
    let found = evaluate(
        "const root = document.createElement('p');
  root.innerHTML = '<i>a</i><b>b</b>';
  const choose = (node) => (node.localName === 'b' ? 1 : 3);
  const filter = { acceptNode(node) { return this === filter ? choose(node) : 2; } };
  function strict(node) { 'use strict'; return this === undefined ? choose(node) : 2; }
  return [filter, strict].map((by) => {
    const walk = document.createTreeWalker(root, 1, by);
    const nodes = document.createNodeIterator(root, 1, by);
    return [walk.nextNode()?.localName, nodes.nextNode()?.localName];
  });",
        json!({}),
        None,
    );
    assert_eq!(found, json!([["b", "b"], ["b", "b"]]));
}
