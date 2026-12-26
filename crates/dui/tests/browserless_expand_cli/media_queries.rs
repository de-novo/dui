//! Media queries answer from the selected viewport and preferences.

use crate::expanded::{expanded_root, expanded_text, find_element_by_class, report_json};
use crate::fixture::{run_expand, write_fixture};
use serde_json::Value;
use std::fs;

#[test]
fn contrast_media_matches_runtime_css_and_geometry_across_cache_changes() {
    let directory = tempfile::tempdir().expect("fixture");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = `
  main { width:40px; height:20px }
  @media (prefers-contrast) { main { height:30px } }
  @media not (prefers-contrast) { main { height:24px } }
  @media not (prefers-contrast:no-preference) { main { height:32px } }
  @media (prefers-contrast:more) { main { width:60px } }
  @media (prefers-contrast:less) { main { width:50px } }
  @media (prefers-contrast:custom) { main { width:70px } }
  @media (forced-colors) { main { height:36px } }
  @media (forced-colors:active) and (prefers-contrast:custom) { main { width:88px } }
  @media not (forced-colors:none) { main { height:38px } }
`;
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
root.className = 'host';
document.body.appendChild(root);
const matches = ['(prefers-contrast)','(prefers-contrast:no-preference)',
  '( PREFERS-CONTRAST : MORE )','(prefers-contrast:less)','(prefers-contrast:custom)',
  '(prefers-contrast:high)','(prefers-contrast:more) and (prefers-contrast:less)',
  '(forced-colors)','(forced-colors:none)','( FORCED-COLORS : ACTIVE )','not (forced-colors:active)']
  .map(q=>Number(matchMedia(q).matches)).join('');
root.dataset.values = [matches,root.offsetWidth,root.offsetHeight].join(',');
"#,
    );
    let out = directory.path().join("expanded.json");
    for (selected, forced, expected) in [
        (None, None, "01000000101,40,24"),
        (Some("more"), None, "10100000101,60,32"),
        (Some("less"), None, "10010000101,50,32"),
        (Some("custom"), None, "10001000101,70,32"),
        (Some("custom"), Some("active"), "10001001010,88,38"),
        (None, Some("active"), "01000001010,40,38"),
        (Some("no-preference"), Some("none"), "01000000101,40,24"),
        (None, None, "01000000101,40,24"),
    ] {
        let mut args = vec!["--execute"];
        let contrast = selected.map(|v| format!("prefers-contrast={v}"));
        let colors = forced.map(|v| format!("forced-colors={v}"));
        for text in [contrast.as_deref(), colors.as_deref()]
            .into_iter()
            .flatten()
        {
            args.extend(["--media-env", text]);
        }
        let (response, stderr) = run_expand(directory.path(), &out, &args);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let host = find_element_by_class(&root, "host").expect("host");
        assert_eq!(
            host["props"]["data-values"]["value"], expected,
            "{selected:?} {}",
            host["style"]
        );
    }
    for (input, expected) in [
        (
            "prefers-contrast=high",
            "prefers-contrast=no-preference|more|less|custom",
        ),
        ("forced-colors=on", "forced-colors=none|active"),
    ] {
        let (response, stderr) =
            run_expand(directory.path(), &out, &["--execute", "--media-env", input]);
        assert_ne!(response["status"], "ok");
        assert!(format!("{response}{stderr}").contains(expected));
    }
}

#[test]
fn executed_color_preference_agrees_with_css_and_live_geometry_across_cache_changes() {
    let directory = tempfile::tempdir().expect("fixture");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = `
  html { color-scheme:dark }
  :root { --size:44px }
  @media (prefers-color-scheme:dark) { :root { --size:72px } }
  main { width:var(--size); height:20px }
  @media not (prefers-color-scheme:dark) { main {height:36px} }
`;
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
root.className = 'host';
document.body.appendChild(root);
const matches = ['(prefers-color-scheme)','(prefers-color-scheme:light)','( PREFERS-COLOR-SCHEME : DARK )','not (prefers-color-scheme:dark)','(prefers-color-scheme:sepia)','(prefers-color-scheme:light) and (prefers-color-scheme:dark)'].map(q=>Number(matchMedia(q).matches)).join('');
root.dataset.values = [matches,root.offsetWidth,root.offsetHeight].join(',');
"#,
    );
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    for (selected, expected) in [
        (None, "110100,44,36"),
        (Some("dark"), "101000,72,20"),
        (Some("light"), "110100,44,36"),
        (None, "110100,44,36"),
    ] {
        let mut args = vec![
            "--execute",
            "--execution-report",
            report.to_str().expect("path"),
        ];
        let option = selected.map(|v| format!("prefers-color-scheme={v}"));
        if let Some(text) = option.as_deref() {
            args.extend(["--media-env", text]);
        }
        let (response, stderr) = run_expand(directory.path(), &out, &args);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let host = find_element_by_class(&root, "host").expect("host");
        let info = report_json(&report);
        assert_eq!(info["preferredColorScheme"], selected.unwrap_or("light"));
        assert_eq!(
            host["props"]["data-values"]["value"], expected,
            "{selected:?} {} {}",
            host["style"], info["measurementReads"]
        );
    }
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &["--execute", "--media-env", "prefers-color-scheme=sepia"],
    );
    assert_ne!(response["status"], "ok");
    assert!(format!("{response}{stderr}").contains("prefers-color-scheme=light|dark"));
}

#[test]
fn executed_media_branches_follow_the_selected_viewport_across_cache_changes() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const queries = [
  '(prefers-reduced-motion)', '(prefers-reduced-motion: reduce)',
  '( PREFERS-REDUCED-MOTION : no-preference )',
  'not (prefers-reduced-motion: reduce)',
  '(hover)', '(hover: hover)', '(hover:none)',
  '(pointer)', '(pointer:fine)', '(pointer:coarse)', '(pointer:none)',
  '(min-width: 400px) and (pointer:fine), (prefers-reduced-motion:reduce)',
  '(prefers-reduced-motion:reduce) and (prefers-reduced-motion:no-preference)',
  '(max-width: 390px) and (pointer:fine)',
];
main.textContent = queries.map(q => Number(matchMedia(q).matches)).join('');
const panel = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
panel.innerHTML = '<defs><clipPath id="entrance"><rect width="20" height="10"/></clipPath></defs><g clip-path="url(#entrance)"></g>';
const group = panel.querySelector('g');
main.appendChild(panel);
if (!matchMedia('(prefers-reduced-motion: reduce)').matches) {
  requestAnimationFrame(() => group.removeAttribute('clip-path'));
}
const cancelled = requestAnimationFrame(() => group.setAttribute('clip-path', 'url(#cancelled)'));
cancelAnimationFrame(cancelled);
document.body.appendChild(main);
"#,
    );
    let out = directory.path().join("out.json");
    for (media, expected) in [
        (vec![], "00111101100001"),
        (
            vec![
                "prefers-reduced-motion=reduce",
                "pointer=coarse",
                "hover=none",
            ],
            "11000011010100",
        ),
        (
            vec!["pointer=none", "prefers-reduced-motion=no-preference"],
            "00111100001000",
        ),
        (vec![], "00111101100001"),
    ] {
        let mut args = vec!["--execute"];
        for choice in media {
            args.extend(["--media-env", choice]);
        }
        let (response, error) = run_expand(directory.path(), &out, &args);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{error} {response}"
        );
        let model: Value =
            serde_json::from_slice(&fs::read(&out).expect("expanded")).expect("model");
        let tree = &model["components"][0]["root"];
        let serialized = tree.to_string();
        assert_eq!(
            serialized.contains("url(#entrance)"),
            args.contains(&"prefers-reduced-motion=reduce"),
            "{args:?}"
        );
        assert!(!serialized.contains("url(#cancelled)"));
        assert!(
            expanded_text(&model["components"][0]["root"]).contains(expected),
            "{args:?} {}",
            expanded_text(&model["components"][0]["root"])
        );
    }
}

#[test]
fn single_device_answers_reach_scripts_and_computed_styles_before_bootstrap() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const main = document.body.appendChild(document.createElement('main'));
main.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
main.className = 'host';
const sheet = document.head.appendChild(document.createElement('style'));
const queries = ['(any-pointer)', '(any-pointer:fine)', '(any-pointer:coarse)', '(any-pointer:none)',
  '(any-hover)', '(any-hover:hover)', 'not (any-hover)', '(any-pointer:coarse) and (min-width:300px)',
  '(prefers-color-scheme)', '(unknown-feature:x)'];
const pairs = queries.map(query => {
  sheet.textContent = 'main { z-index:1 } @media ' + query + ' { main { z-index:2 } }';
  return [matchMedia(query).matches, getComputedStyle(main).zIndex === '2'];
});
const bits = index => pairs.map(pair => Number(pair[index])).join('');
main.dataset.values = [window.bootMedia, bits(0), bits(1)].join('/');
"#,
    );
    let bootstrap = root.join("project/bootstrap.js");
    fs::write(
        &bootstrap,
        r#"
const input = window.__browserlessState;
window.bootMedia = [input.media.pointer, Object.keys(input.media).length,
  Object.hasOwn(input, '_duiMediaAnswers')].join(',');
input.media.pointer = 'none';
input.media.hover = 'hover';
"#,
    )
    .expect("bootstrap");
    let out = root.join("out.json");
    for (pointer, hover, expected) in [
        ("fine", "hover", "1100110010"),
        ("coarse", "none", "1010001110"),
        ("none", "none", "0001001010"),
    ] {
        let (response, error) = run_expand(
            root,
            &out,
            &[
                "--execute",
                "--execute-bootstrap-js",
                bootstrap.to_str().expect("path"),
                "--media-env",
                &format!("pointer={pointer}"),
                "--media-env",
                &format!("hover={hover}"),
            ],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{error} {response}"
        );
        let tree = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let host = find_element_by_class(&tree, "host").expect("host");
        assert_eq!(
            host["props"]["data-values"]["value"],
            format!("{pointer},6,false/{expected}/{expected}")
        );
    }
}
