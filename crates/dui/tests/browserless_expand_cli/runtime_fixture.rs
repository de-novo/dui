//! Scripts that change a styled target, and what the model says about it.

use crate::expanded::{expanded_root, find_element_by_tag, style_entries, style_length_px};
use std::{fs, path::Path};

/// Neutral fixture for #922: a text cell measures its own overflow with `scrollWidth` and, on
/// overflow, swaps itself for wrapper markup and rewrites a status line elsewhere. dui answers
/// `scrollWidth` with NaN, so the comparison is false and neither mutation happens. The cell
/// was committed before the read and never changes afterwards, and so was the status line, so
/// only a document-wide taint keeps their branch-dependent values out of the facts.
pub(crate) fn overflow_switch_script(measure: &str) -> String {
    format!(
        r#"
const style = document.createElement('style');
style.textContent = '.cell {{ padding-left: 12px; overflow: hidden; white-space: nowrap; width: 40px; }} .tip {{ padding-left: 0px; overflow: visible; }} .status {{ margin-top: 3px; }}';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const status = document.createElement('p');
status.className = 'status';
status.textContent = 'fits';
const cell = document.createElement('div');
cell.className = 'cell';
cell.textContent = 'A long text value that is wider than its cell';
root.append(status, cell);
document.body.appendChild(root);
if ({measure}) {{
  const tip = document.createElement('span');
  tip.className = 'tip';
  tip.textContent = cell.textContent;
  cell.replaceWith(tip);
  status.textContent = 'overflows';
}}
"#
    )
}

pub(crate) fn runtime_style_script(setup: &str) -> String {
    format!(
        r#"
{setup}
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
main.appendChild(window.__duiTarget);
document.body.appendChild(main);
"#
    )
}

pub(crate) fn insert_head_fixture_markup(root: &Path, markup: &str) {
    let html_path = root.join("project/dist/index.html");
    let html = fs::read_to_string(&html_path).expect("fixture html");
    fs::write(
        html_path,
        html.replace("</head>", &format!("{markup}</head>")),
    )
    .expect("fixture html with head markup");
}

pub(crate) fn runtime_target_script(setup: &str) -> String {
    runtime_style_script(&format!(
        r#"
const target = document.createElement('span');
target.setAttribute('class', 'runtime-order-target');
target.textContent = 'ordered';
window.__duiTarget = target;
{setup}
"#
    ))
}

pub(crate) fn runtime_order_font_size(out: &Path) -> Option<f64> {
    let root = expanded_root(out, "src/routes/login.tsx#LoginCard");
    let target = find_element_by_tag(&root, "span").expect("executed span");
    style_entries(target, "fontSize")
        .into_iter()
        .find_map(style_length_px)
}

pub(crate) fn runtime_target_prop(out: &Path, name: &str) -> Option<String> {
    let root = expanded_root(out, "src/routes/login.tsx#LoginCard");
    let target = find_element_by_tag(&root, "span").expect("executed span");
    target["props"][name]["value"].as_str().map(str::to_owned)
}
