//! AppKit exposes independent masks for highlight and on. The alternate
//! content is visible when exactly one active mask changes the contents.
use super::{
    F,
    bindings::{last, list},
};

const CONTENTS: u8 = 1;

pub fn bits(value: &F) -> Option<u8> {
    if let Some(n) = value.number() {
        return (n.fract() == 0. && (0.0..16.0).contains(&n)).then_some(n as u8);
    }
    list(value).iter().try_fold(0, |mask, name| {
        Some(
            mask | match last(name.text()?) {
                "noCellMask" => 0,
                "contentsCellMask" => CONTENTS,
                "pushInCellMask" => 2,
                "changeGrayCellMask" => 4,
                "changeBackgroundCellMask" => 8,
                _ => return None,
            },
        )
    })
}

fn matches(given: &F, name: &str, word: &F) -> bool {
    given
        .field(name)
        .is_some_and(|v| v == word || v.text().is_some_and(|s| Some(last(s)) == word.text()))
}

pub fn visible(rule: &F, mut given: F) -> F {
    if !rule.is_object()
        || rule
            .at("unless")
            .pairs()
            .iter()
            .any(|(name, words)| words.items().iter().any(|word| matches(&given, name, word)))
    {
        return given;
    }
    let mode = rule
        .string("by")
        .and_then(|k| given.string(k))
        .map(last)
        .or_else(|| {
            rule.at("made")
                .pairs()
                .iter()
                .find(|(k, _)| given.has(k))
                .and_then(|(_, v)| v.text())
        })
        .or_else(|| rule.string("usual"))
        .unwrap_or_default();
    let usual = rule.at("masks").at(mode).items();
    let sign = rule
        .at("signs")
        .items()
        .iter()
        .any(|v| v.text() == Some(mode));
    let mut swapped = false;
    let mut hidden = vec![];
    for (i, state) in rule.at("states").items().iter().enumerate() {
        let Some(mask) = state
            .string("masks")
            .and_then(|k| given.field(k))
            .or_else(|| usual.get(i))
            .and_then(bits)
        else {
            continue;
        };
        let mut names = state
            .at("says")
            .pairs()
            .iter()
            .filter(|(k, v)| matches(&given, k, v))
            .peekable();
        if names.peek().is_none() {
            continue;
        }
        swapped ^= mask & CONTENTS != 0;
        let seen = state.at("seen").number().unwrap_or_default() as u8 | u8::from(sign);
        if mask & seen == 0 {
            hidden.extend(names.map(|(k, _)| k.as_str()))
        }
    }
    if !swapped {
        hidden.extend(rule.at("other").items().iter().filter_map(F::text))
    }
    for k in hidden {
        given.assign(k, None)
    }
    given
}
