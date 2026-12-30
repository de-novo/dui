//! Asks Chrome again about the CSS that it did not parse for some cells of the web column.
//! `gpui-pictures unparsed`
//!
//! `unproven-cells.json` keeps the exact declaration of each such cell. Once Chrome parses it,
//! a picture of Chrome can prove the cell, so the cell has to leave the list.

use crate::{Result, jobs};
use dui_chromium::Chrome;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;

pub const USAGE: &str = "gpui-pictures unparsed";

/// Every Chrome parses this one. An answer without it says nothing about the others.
const CONTROL: (&str, &str) = ("color", "red");

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
struct Declaration(String, String);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Lists {
    unparsed_by_chrome: BTreeMap<String, Declaration>,
}

fn listed() -> Result<BTreeMap<String, Declaration>> {
    let lists: Lists = serde_json::from_str(include_str!(
        "../../../../adapters/render-web/model-validator/unproven-cells.json"
    ))?;
    Ok(lists.unparsed_by_chrome)
}

/// Those of `declarations` that Chrome parses.
fn parsed(
    chrome: &mut Chrome,
    tab: &str,
    declarations: &[Declaration],
) -> Result<Vec<Declaration>> {
    let ask = format!(
        "{}.filter(([property, value]) => CSS.supports(property, value))",
        json!(declarations)
    );
    Ok(serde_json::from_value(chrome.evaluate(tab, &ask)?)?)
}

/// The cells whose declaration is among those that Chrome parses.
fn provable(cells: &BTreeMap<String, Declaration>, parsed: &[Declaration]) -> Result<Vec<String>> {
    let (property, value) = CONTROL;
    if !parsed.contains(&Declaration(property.into(), value.into())) {
        return Err(format!("Chrome does not say that it parses {property}: {value}").into());
    }
    let now = cells
        .iter()
        .filter(|(_, declaration)| parsed.contains(declaration));
    Ok(now
        .map(|(cell, Declaration(property, value))| {
            format!("{cell}: Chrome now parses {property}: {value}, so the cell can be proven")
        })
        .collect())
}

pub fn run() -> Result<()> {
    let cells = listed()?;
    let (property, value) = CONTROL;
    let mut asked = vec![Declaration(property.into(), value.into())];
    asked.extend(cells.values().cloned());
    let program = jobs::browser()?;
    let program = program.to_str().ok_or("unreadable path of Chrome")?;
    let mut chrome = Chrome::start(program, &["--no-sandbox", "--disable-dev-shm-usage"])?;
    let tab = chrome.open_tab()?;
    let now = provable(&cells, &parsed(&mut chrome, &tab, &asked)?)?;
    if !now.is_empty() {
        return Err(now.join("\n").into());
    }
    println!(
        "Chrome still parses none of the {} declarations",
        cells.len()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chrome_that_parses_a_declaration_names_its_cell() {
        let one = |property: &str, value: &str| Declaration(property.into(), value.into());
        let fit = one("text-fit", "per-line");
        let avoid = one("break-inside", "avoid-region");
        let cells = BTreeMap::from([
            ("style.textFit=per-line".to_owned(), fit),
            ("style.breakInside=avoid-region".to_owned(), avoid.clone()),
        ]);
        let control = one(CONTROL.0, CONTROL.1);
        let none = provable(&cells, std::slice::from_ref(&control)).expect("answer");
        assert_eq!(none, Vec::<String>::new());
        let message = "style.breakInside=avoid-region: Chrome now parses break-inside: \
                       avoid-region, so the cell can be proven";
        let found = provable(&cells, &[control, avoid.clone()]).expect("answer");
        assert_eq!(found, [message]);
        assert!(provable(&cells, &[avoid]).is_err());
    }

    #[test]
    fn the_list_has_the_declarations_of_the_web_column() {
        assert!(!listed().expect("unproven-cells.json").is_empty());
    }
}
