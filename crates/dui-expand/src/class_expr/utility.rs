//! Which utility class of a class list overrides an earlier one.

use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Eq, PartialEq)]
enum UtilityCertainty {
    Exact,
    Uncertain,
    NonConflicting,
}

fn last_modifier_colon(token: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut last = None;
    for (index, character) in token.char_indices() {
        match character {
            '[' | '(' => depth += 1,
            ']' | ')' => depth = depth.saturating_sub(1),
            ':' if depth == 0 => last = Some(index),
            _ => {}
        }
    }
    last
}

fn split_class_modifiers(token: &str) -> &str {
    last_modifier_colon(token).map_or(token, |index| &token[index + 1..])
}

fn class_modifiers(token: &str) -> &str {
    last_modifier_colon(token).map_or("", |index| &token[..index])
}

type Group = (&'static str, UtilityCertainty);

const fn exact(group: &'static str) -> Group {
    (group, UtilityCertainty::Exact)
}

const fn uncertain(group: &'static str) -> Group {
    (group, UtilityCertainty::Uncertain)
}

/// Utilities that are one whole name, by the group they set.
const NAMES: &[(&str, &[&str])] = &[
    (
        "display",
        &[
            "block",
            "inline-block",
            "inline",
            "flex",
            "inline-flex",
            "grid",
            "inline-grid",
            "hidden",
            "table",
            "contents",
            "flow-root",
            "list-item",
        ],
    ),
    (
        "position",
        &["static", "fixed", "absolute", "relative", "sticky"],
    ),
    ("visibility", &["visible", "invisible", "collapse"]),
    (
        "flex-direction",
        &[
            "flex-row",
            "flex-row-reverse",
            "flex-col",
            "flex-col-reverse",
        ],
    ),
    (
        "flex-wrap",
        &["flex-wrap", "flex-wrap-reverse", "flex-nowrap"],
    ),
    (
        "flex",
        &["flex-1", "flex-auto", "flex-initial", "flex-none"],
    ),
    ("border-radius", &["rounded"]),
    ("text-overflow", &["truncate"]),
    (
        "text-decoration-line",
        &["underline", "overline", "line-through", "no-underline"],
    ),
    (
        "user-select",
        &["select-none", "select-text", "select-all", "select-auto"],
    ),
    ("appearance", &["appearance-none", "appearance-auto"]),
];

/// Utilities that are a prefix and a value. The first match decides, so a longer prefix stands
/// before the prefix it starts with.
const PREFIXES: &[(&str, &str)] = &[
    ("z-", "z"),
    ("order-", "order"),
    ("col-", "grid-column"),
    ("row-", "grid-row"),
    ("grow", "grow"),
    ("shrink", "shrink"),
    ("basis-", "basis"),
    ("justify-items-", "justify-items"),
    ("justify-self-", "justify-self"),
    ("items-", "align-items"),
    ("content-", "align-content"),
    ("self-", "align-self"),
    ("justify-", "justify-content"),
    ("place-content-", "place-content"),
    ("place-items-", "place-items"),
    ("place-self-", "place-self"),
    ("gap-x-", "column-gap"),
    ("gap-y-", "row-gap"),
    ("gap-", "gap"),
    ("size-", "size"),
    ("min-w-", "min-width"),
    ("max-w-", "max-width"),
    ("min-h-", "min-height"),
    ("max-h-", "max-height"),
    ("w-", "width"),
    ("h-", "height"),
    ("m-", "margin"),
    ("mx-", "margin-x"),
    ("my-", "margin-y"),
    ("ms-", "margin-inline-start"),
    ("me-", "margin-inline-end"),
    ("mt-", "margin-top"),
    ("mr-", "margin-right"),
    ("mb-", "margin-bottom"),
    ("ml-", "margin-left"),
    ("p-", "padding"),
    ("px-", "padding-x"),
    ("py-", "padding-y"),
    ("ps-", "padding-inline-start"),
    ("pe-", "padding-inline-end"),
    ("pt-", "padding-top"),
    ("pr-", "padding-right"),
    ("pb-", "padding-bottom"),
    ("pl-", "padding-left"),
    ("inset-x-", "inset-x"),
    ("inset-y-", "inset-y"),
    ("inset-", "inset"),
    ("top-", "top"),
    ("right-", "right"),
    ("bottom-", "bottom"),
    ("left-", "left"),
    ("start-", "inset-inline-start"),
    ("end-", "inset-inline-end"),
    ("rounded-", "border-radius"),
    ("outline-", "outline"),
    ("leading-", "line-height"),
    ("tracking-", "letter-spacing"),
    ("whitespace-", "white-space"),
    ("underline-offset-", "text-underline-offset"),
    ("decoration-", "text-decoration"),
    ("opacity-", "opacity"),
    ("transition", "transition"),
    ("duration-", "transition-duration"),
    ("ease-", "transition-timing"),
    ("delay-", "transition-delay"),
    ("animate-", "animation"),
    ("pointer-events-", "pointer-events"),
    ("cursor-", "cursor"),
    ("overflow-x-", "overflow-x"),
    ("overflow-y-", "overflow-y"),
    ("overflow-", "overflow"),
    ("translate-x-", "translate-x"),
    ("translate-y-", "translate-y"),
    ("translate-", "translate"),
    ("rotate-", "rotate"),
    ("scale-x-", "scale-x"),
    ("scale-y-", "scale-y"),
    ("scale-", "scale"),
    ("transform", "transform"),
    ("sr-only", "sr"),
    ("not-sr-only", "sr"),
    ("isolate", "isolation"),
    ("isolation-", "isolation"),
];

const BACKGROUND_PREFIXES: &[(&str, &str)] = &[
    ("bg-clip-", "background-clip"),
    ("bg-origin-", "background-origin"),
    ("bg-fixed", "background-attachment"),
    ("bg-local", "background-attachment"),
    ("bg-scroll", "background-attachment"),
    ("bg-gradient", "background-image"),
    ("bg-radial", "background-image"),
    ("bg-conic", "background-image"),
    ("bg-[image:", "background-image"),
    ("bg-cover", "background-size"),
    ("bg-contain", "background-size"),
    ("bg-[size:", "background-size"),
    ("bg-[length:", "background-size"),
    ("bg-center", "background-position"),
    ("bg-top", "background-position"),
    ("bg-bottom", "background-position"),
    ("bg-left", "background-position"),
    ("bg-right", "background-position"),
    ("bg-[position:", "background-position"),
    ("bg-repeat", "background-repeat"),
    ("bg-no-repeat", "background-repeat"),
];

fn group_of_prefix(base: &str, prefixes: &[(&str, &'static str)]) -> Option<Group> {
    prefixes
        .iter()
        .find(|(prefix, _)| base.starts_with(prefix))
        .map(|(_, group)| exact(group))
}

/// Whether the utility is `name`, alone or with a value.
fn is_utility(base: &str, name: &str) -> bool {
    base.strip_prefix(name)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
}

fn utility_group(token: &str, theme: Option<&BTreeMap<String, Vec<String>>>) -> Group {
    let base = split_class_modifiers(token)
        .trim_start_matches('!')
        .trim_end_matches('!')
        .trim_start_matches('-');
    if base.is_empty() {
        return ("unknown", UtilityCertainty::NonConflicting);
    }
    if base.starts_with('[') {
        return ("arbitrary-property", UtilityCertainty::NonConflicting);
    }
    if let Some((group, _)) = NAMES.iter().find(|(_, names)| names.contains(&base)) {
        return exact(group);
    }
    if is_utility(base, "border") {
        return border_group(base);
    }
    if is_utility(base, "ring") {
        return uncertain("ring");
    }
    if is_utility(base, "shadow") {
        return uncertain("shadow");
    }
    if base.starts_with("bg-") {
        return background_group(base);
    }
    if let Some(value) = base.strip_prefix("text-") {
        return text_group(value, theme);
    }
    if let Some(value) = base.strip_prefix("font-") {
        return font_group(value);
    }
    if let Some(group) = group_of_prefix(base, PREFIXES) {
        return group;
    }
    if base.contains('/') && !base.contains('[') {
        return ("named-group", UtilityCertainty::NonConflicting);
    }
    uncertain("unknown")
}

fn border_group(base: &str) -> Group {
    if base.starts_with("border-spacing-") {
        return exact("border-spacing");
    }
    if base.starts_with("border-collapse") || base == "border-separate" {
        return exact("border-collapse");
    }
    if matches!(
        base,
        "border-solid"
            | "border-dashed"
            | "border-dotted"
            | "border-double"
            | "border-hidden"
            | "border-none"
    ) {
        return exact("border-style");
    }
    // The value of a side is a width or a colour.
    for (side, group) in [
        ("border-t", "border-top"),
        ("border-r", "border-right"),
        ("border-b", "border-bottom"),
        ("border-l", "border-left"),
    ] {
        if is_utility(base, side) {
            return uncertain(group);
        }
    }
    if base.starts_with("border-x-") {
        return exact("border-x-width");
    }
    if base.starts_with("border-y-") {
        return exact("border-y-width");
    }
    if matches!(
        base,
        "border" | "border-0" | "border-2" | "border-4" | "border-8"
    ) || base.starts_with("border-[")
    {
        return exact("border-width");
    }
    exact("border-color")
}

fn background_group(base: &str) -> Group {
    if let Some(group) = group_of_prefix(base, BACKGROUND_PREFIXES) {
        return group;
    }
    if base.starts_with("bg-[") && !base.starts_with("bg-[color:") {
        return ("background-arbitrary", UtilityCertainty::NonConflicting);
    }
    exact("background-color")
}

fn text_group(value: &str, theme: Option<&BTreeMap<String, Vec<String>>>) -> Group {
    let in_theme = |scale: &str| {
        theme
            .and_then(|theme| theme.get(scale))
            .is_some_and(|keys| keys.iter().any(|key| key == value))
    };
    if matches!(
        value,
        "left" | "center" | "right" | "justify" | "start" | "end"
    ) {
        return exact("text-align");
    }
    if value.starts_with("[length:") || value.starts_with("[size:") {
        return exact("font-size");
    }
    if value.starts_with("[color:") {
        return exact("text-color");
    }
    if in_theme("text") {
        return exact("font-size");
    }
    if in_theme("color") {
        return exact("text-color");
    }
    if matches!(
        value,
        "xs" | "sm"
            | "base"
            | "lg"
            | "xl"
            | "2xl"
            | "3xl"
            | "4xl"
            | "5xl"
            | "6xl"
            | "7xl"
            | "8xl"
            | "9xl"
    ) {
        return exact("font-size");
    }
    if value.starts_with('[') {
        return uncertain("text-arbitrary");
    }
    exact("text-color")
}

fn font_group(value: &str) -> Group {
    if matches!(
        value,
        "thin"
            | "extralight"
            | "light"
            | "normal"
            | "medium"
            | "semibold"
            | "bold"
            | "extrabold"
            | "black"
    ) {
        exact("font-weight")
    } else {
        exact("font-family")
    }
}

fn same_conflict_group(left: &str, right: &str) -> bool {
    left == right
}

fn possible_conflict_group(left: &str, right: &str) -> bool {
    if same_conflict_group(left, right) {
        return true;
    }
    let margin = |group: &str| group.starts_with("margin");
    let padding = |group: &str| group.starts_with("padding");
    if margin(left) && margin(right) || padding(left) && padding(right) {
        // A partial box-side utility never removes an earlier partial or overall utility:
        // the earlier utility still controls at least one side. A later overall utility
        // is a definite removal and is handled in merge_class_list_alternative.
        return false;
    }
    let sizing = |group: &str| matches!(group, "size" | "width" | "height");
    if sizing(left) && sizing(right) {
        return false;
    }
    let border_width = |group: &str| {
        matches!(
            group,
            "border-width"
                | "border-x-width"
                | "border-y-width"
                | "border-top"
                | "border-right"
                | "border-bottom"
                | "border-left"
        )
    };
    if border_width(left) && border_width(right) {
        if left == "border-width" || right == "border-width" {
            return true;
        }
        let horizontal =
            |group: &str| matches!(group, "border-x-width" | "border-right" | "border-left");
        let vertical =
            |group: &str| matches!(group, "border-y-width" | "border-top" | "border-bottom");
        return (horizontal(left) && horizontal(right)) || (vertical(left) && vertical(right));
    }
    let font_metrics =
        |group: &str| matches!(group, "font-size" | "line-height" | "text-arbitrary");
    if font_metrics(left) && font_metrics(right) {
        return true;
    }
    left == "unknown" || right == "unknown"
}

fn later_fully_overrides_earlier(earlier: &str, later: &str) -> bool {
    let box_overall = |overall: &str, prefix: &str| {
        later == overall && earlier.starts_with(prefix) && earlier != overall
    };
    box_overall("padding", "padding")
        || box_overall("margin", "margin")
        || (later == "size" && matches!(earlier, "width" | "height"))
        || (later == "border-width"
            && matches!(
                earlier,
                "border-x-width"
                    | "border-y-width"
                    | "border-top"
                    | "border-right"
                    | "border-bottom"
                    | "border-left"
            ))
}

pub(super) fn merge_class_list_alternative(
    alternative: &str,
    theme: Option<&BTreeMap<String, Vec<String>>>,
) -> (String, BTreeSet<String>) {
    let tokens: Vec<&str> = alternative.split_ascii_whitespace().collect();
    if tokens.len() < 2 {
        return (alternative.to_owned(), BTreeSet::new());
    }
    let classified: Vec<_> = tokens
        .iter()
        .map(|token| (class_modifiers(token), utility_group(token, theme)))
        .collect();
    let mut definite = vec![false; tokens.len()];
    let mut uncertain = BTreeSet::new();
    for earlier in 0..tokens.len() {
        for later in earlier + 1..tokens.len() {
            let (left_modifiers, (left_group, left_certainty)) = classified[earlier];
            let (right_modifiers, (right_group, right_certainty)) = classified[later];
            if left_modifiers != right_modifiers
                || left_certainty == UtilityCertainty::NonConflicting
                || right_certainty == UtilityCertainty::NonConflicting
            {
                continue;
            }
            if left_certainty == UtilityCertainty::Exact
                && right_certainty == UtilityCertainty::Exact
                && (same_conflict_group(left_group, right_group)
                    || later_fully_overrides_earlier(left_group, right_group))
            {
                definite[earlier] = true;
            } else if possible_conflict_group(left_group, right_group) {
                uncertain.insert(tokens[earlier].to_owned());
            }
        }
    }
    let kept = tokens
        .iter()
        .enumerate()
        .filter(|(index, _)| !definite[*index])
        .map(|(_, token)| *token)
        .collect::<Vec<_>>()
        .join(" ");
    (kept, uncertain)
}
