//! The names that a web page finds, so that the trial can refuse an API that it lacks by name.
use crate::Result;
use regex::Regex;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

pub const FILE: &str = "adapters/rust-dom-trial/dom/names.txt";
/// Chrome's own list of globals. It has APIs that TypeScript does not declare.
const GLOBALS: &str = "rules/browser-window-apis.v1.json";

/// TypeScript's DOM library, whichever platform package npm installed.
fn library() -> Result<String> {
    let packages = Path::new("node_modules/@typescript");
    for entry in fs::read_dir(packages)? {
        let file = entry?.path().join("lib/lib.dom.d.ts");
        if file.is_file() {
            return Ok(fs::read_to_string(file)?);
        }
    }
    Err("install the repository's npm dependencies with npm ci".into())
}

/// One line for each interface of the trial: its own members and those of its mixins.
pub fn names() -> Result<String> {
    let library = library()?;
    let head = Regex::new(r"^interface (\w+)(?:<[^{]*>)?(?: extends ([^{]+))? \{$")?;
    let member =
        Regex::new(r#"^    (?:readonly |get |set |function )?"?([A-Za-z_]\w*)"?\??[(:<]"#)?;
    let global = Regex::new(r"^declare (?:var|function) (\w+)")?;
    let mut own: BTreeMap<&str, (Vec<&str>, BTreeSet<&str>)> = BTreeMap::new();
    let mut globals = BTreeSet::new();
    let mut open = None;
    for line in library.lines() {
        if line == "declare namespace CSS {" {
            open = Some("CSS");
        } else if let Some(found) = head.captures(line) {
            let name = found.get(1).ok_or("a name")?.as_str();
            let parents = found.get(2).map_or("", |list| list.as_str());
            let entry = own.entry(name).or_default();
            entry.0.extend(parents.split(',').filter_map(|parent| {
                let parent = parent.trim().split('<').next()?;
                (!parent.is_empty()).then_some(parent)
            }));
            open = Some(name);
        } else if line == "}" {
            open = None;
        } else if let (Some(name), Some(found)) = (open, member.captures(line)) {
            let member = found.get(1).ok_or("a member")?.as_str();
            own.entry(name).or_default().1.insert(member);
        } else if let Some(found) = global.captures(line) {
            globals.insert(found.get(1).ok_or("a global")?.as_str().to_owned());
        }
    }
    let chrome: Value = serde_json::from_slice(&fs::read(GLOBALS)?)?;
    let chrome = chrome["globals"].as_array().ok_or("a list of globals")?;
    globals.extend(chrome.iter().filter_map(Value::as_str).map(str::to_owned));

    let mut out = String::new();
    for &(interface, _) in crate::dom::api::INTERFACES {
        let mut all = BTreeSet::new();
        let mut next = vec![interface];
        while let Some(name) = next.pop() {
            let Some((parents, members)) = own.get(name) else {
                continue;
            };
            all.extend(members.iter().copied());
            // A parent that has a line of its own is looked up there.
            next.extend(parents.iter().filter(|parent| {
                !crate::dom::api::INTERFACES
                    .iter()
                    .any(|(own, _)| own == *parent)
            }));
        }
        all.remove("constructor");
        let all: Vec<_> = all.into_iter().collect();
        out += &format!("{interface}: {}\n", all.join(" "));
    }
    let globals: Vec<_> = globals.into_iter().collect();
    out += &format!("globals: {}\n", globals.join(" "));
    Ok(out)
}
