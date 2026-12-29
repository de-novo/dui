use super::{F, Input, Table, includes};
use dui_core::source_model::ControlState;
use serde::Serialize;
use std::collections::BTreeMap;

fn brief(name: &str) -> bool {
    matches!(name, "hovered" | "pressed" | "focused")
}

fn has(states: &F, name: &str) -> bool {
    includes(states, name)
        || (name == "selected" && includes(states, "checked"))
        || (matches!(name, "selected" | "indeterminate") && includes(states, "mixed"))
}

pub(super) fn holds(rule: &F, states: &F, control: Option<&F>) -> bool {
    rule.string("while").is_none_or(|condition| {
        condition.split(" or ").any(|all| {
            all.split(" and ").all(|word| {
                let name = word.strip_prefix('!').unwrap_or(word);
                let present = if let Some(key) = name.strip_prefix("has:") {
                    control.is_some_and(|c| c.at("numbers").has(key))
                } else if let Some(variant) = name.strip_prefix("variant:") {
                    control.is_some_and(|c| c.string("variant").unwrap_or("undefined") == variant)
                } else {
                    has(states, name)
                };
                present == (name == word)
            })
        })
    })
}

#[derive(Debug, PartialEq)]
pub(super) enum Wait {
    Off,
    Unknown,
    For(Vec<String>),
}

impl Table {
    pub(super) fn waits(&self, state: Option<&str>, states: &F) -> Wait {
        let mut waiting = Vec::new();
        for word in state.into_iter().flat_map(|s| s.split(['/', '+'])) {
            let word = self.0.at("states").string(word).unwrap_or(word);
            if word.is_empty() {
                continue;
            }
            let name = word.strip_prefix('!').unwrap_or(word);
            if ControlState::named(name).is_none() {
                return Wait::Unknown;
            }
            if brief(word) {
                waiting.push(word.into())
            } else if has(states, name) != (word == name) {
                return Wait::Off;
            }
        }
        Wait::For(waiting)
    }

    pub(super) fn item_state(&self, kind: &str, part: &F) -> bool {
        part.has("on")
            && includes(self.0.at("itemized"), kind)
            && !part
                .string("state")
                .is_some_and(|s| s.split(['/', '+']).any(brief))
    }

    pub(super) fn level(&self, input: &Input, state: Option<&str>) -> i32 {
        let owner = input.path.rsplit_once('.').map_or("", |(name, _)| name);
        let theme = input
            .platform
            .at("weaker")
            .items()
            .iter()
            .filter_map(F::text)
            .any(|s| owner.ends_with(s));
        let normal = state.is_some_and(|s| self.0.at("states").string(s) == Some(""));
        i32::from(!theme) * 10 - i32::from(normal) + i32::from(input.specific)
    }
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    style: Vec<F>,
    unresolved_style: Vec<F>,
}

/// Styles outside the mapped parts can apply directly to the control only
/// when every state is known. Keep the original location on model gaps.
pub fn shown(table: &Table, node: &F) -> Shown {
    let mut out = Shown::default();
    let states = node.at("state");
    for part in node.at("parts").items() {
        let names = part.string("state").into_iter().flat_map(|s| s.split('/'));
        let known = names.clone().filter(|s| ControlState::named(s).is_some());
        let off = known
            .clone()
            .any(|s| !includes(states, s) && !(s == "selected" && includes(states, "checked")));
        if off && !table.item_state(node.string("kind").unwrap_or_default(), part) {
            continue;
        }
        out.unresolved_style
            .extend_from_slice(part.at("unresolvedStyle").items());
        let style = part.at("style").items();
        if !off && !part.has("on") && known.count() == names.count() {
            out.style.extend_from_slice(style);
        } else {
            let target = [part.string("on"), part.string("state")]
                .into_iter()
                .flatten()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" in the state ");
            for decl in style {
                let property = decl.string("property").unwrap_or("undefined");
                let kind = node.string("type").unwrap_or("undefined");
                let reason =
                    format!("The {property} of {target} of {kind} has no place in the model");
                let mut error = F::Record(decl.at("from").pairs().to_vec());
                error.put("reason", F::Text(reason));
                out.unresolved_style.push(error);
            }
        }
    }
    out
}

fn range(name: &str, count: usize) -> Option<std::ops::Range<usize>> {
    let (target, range) = if let Some((key, number)) = name.split_once('-') {
        let i = number.parse::<usize>().ok()?;
        (key, i.saturating_sub(1).min(count)..i.min(count))
    } else {
        (name, 0..count)
    };
    matches!(
        target,
        "page" | "child" | "item" | "cell" | "sliver" | "row"
    )
    .then_some(range)
}

/// Apply by index so a child keeps its own style and object identity.
pub fn children(node: &F) -> (Vec<usize>, BTreeMap<usize, Vec<usize>>) {
    let kinds = node.at("children").items();
    let mut edits = BTreeMap::<usize, Vec<usize>>::new();
    let mut rest = Vec::new();
    for (i, part) in node.at("parts").items().iter().enumerate() {
        if let Some(range) = part.string("on").and_then(|name| range(name, kinds.len()))
            && !part.has("state")
            && part.at("unresolvedStyle").items().is_empty()
            && kinds[range.clone()]
                .iter()
                .all(|k| k.text() == Some("element"))
        {
            for child in range {
                edits.entry(child).or_default().push(i)
            }
        } else {
            rest.push(i)
        }
    }
    (rest, edits)
}

#[cfg(test)]
mod tests {
    use super::{F, Table, Wait};

    #[test]
    fn waits_only_for_transient_states() -> serde_json::Result<()> {
        let table = Table::load()?;
        let waits = |word, states: &[&str]| {
            table.waits(
                Some(word),
                &F::List(states.iter().map(|s| F::Text((*s).into())).collect()),
            )
        };
        assert_eq!(waits("selected", &["checked"]), Wait::For(vec![]));
        assert_eq!(waits("selected", &[]), Wait::Off);
        assert_eq!(
            waits("selected/hovered", &["selected"]),
            Wait::For(vec!["hovered".into()])
        );
        assert_eq!(waits("enabled", &["disabled"]), Wait::Off);
        assert_eq!(waits("dragged", &[]), Wait::For(vec!["pressed".into()]));
        assert_eq!(waits("saved", &[]), Wait::Unknown);
        Ok(())
    }
}
