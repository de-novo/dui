//! Which utility classes of a list override each other.

use std::collections::{BTreeMap, BTreeSet};

/// The conflict group of a utility class and how sure it is.
type UtilityConflict = (&'static str, UtilityCertainty);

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

const fn exact(group: &'static str) -> UtilityConflict {
    (group, UtilityCertainty::Exact)
}

fn utility_group(token: &str, theme: Option<&BTreeMap<String, Vec<String>>>) -> UtilityConflict {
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
    if let Some(group) = layout_conflict(base) {
        return group;
    }
    if base == "border" || base.starts_with("border-") {
        return border_conflict(base);
    }
    if base.starts_with("rounded-") || base == "rounded" {
        return exact("border-radius");
    }
    if base.starts_with("outline-") {
        return exact("outline");
    }
    if base.starts_with("ring-") || base == "ring" {
        return ("ring", UtilityCertainty::Uncertain);
    }
    if base.starts_with("bg-") {
        if base.starts_with("bg-clip-") {
            return exact("background-clip");
        }
        if base.starts_with("bg-origin-") {
            return exact("background-origin");
        }
        if base.starts_with("bg-fixed")
            || base.starts_with("bg-local")
            || base.starts_with("bg-scroll")
        {
            return exact("background-attachment");
        }
        if base.starts_with("bg-gradient")
            || base.starts_with("bg-radial")
            || base.starts_with("bg-conic")
            || base.starts_with("bg-[image:")
        {
            return exact("background-image");
        }
        if base.starts_with("bg-cover")
            || base.starts_with("bg-contain")
            || base.starts_with("bg-[size:")
            || base.starts_with("bg-[length:")
        {
            return exact("background-size");
        }
        if base.starts_with("bg-center")
            || base.starts_with("bg-top")
            || base.starts_with("bg-bottom")
            || base.starts_with("bg-left")
            || base.starts_with("bg-right")
            || base.starts_with("bg-[position:")
        {
            return exact("background-position");
        }
        if base.starts_with("bg-repeat") || base.starts_with("bg-no-repeat") {
            return exact("background-repeat");
        }
        if base.starts_with("bg-[") && !base.starts_with("bg-[color:") {
            return ("background-arbitrary", UtilityCertainty::NonConflicting);
        }
        return exact("background-color");
    }
    if let Some(suffix) = base.strip_prefix("text-") {
        return text_conflict(base, suffix, theme);
    }
    if base.starts_with("font-") {
        return font_conflict(base);
    }
    if let Some(group) = typography_conflict(base).or_else(|| effect_conflict(base)) {
        return group;
    }
    if base.contains('/') && !base.contains('[') {
        return ("named-group", UtilityCertainty::NonConflicting);
    }
    ("unknown", UtilityCertainty::Uncertain)
}

/// The first prefix of a layout utility decides its conflict group.
const LAYOUT_PREFIXES: &[(&str, &str)] = &[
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
];

fn layout_conflict(base: &str) -> Option<UtilityConflict> {
    let group = match base {
        "block" | "inline-block" | "inline" | "flex" | "inline-flex" | "grid" | "inline-grid"
        | "hidden" | "table" | "contents" | "flow-root" | "list-item" => "display",
        "static" | "fixed" | "absolute" | "relative" | "sticky" => "position",
        "visible" | "invisible" | "collapse" => "visibility",
        "flex-row" | "flex-row-reverse" | "flex-col" | "flex-col-reverse" => "flex-direction",
        "flex-wrap" | "flex-wrap-reverse" | "flex-nowrap" => "flex-wrap",
        "flex-1" | "flex-auto" | "flex-initial" | "flex-none" => "flex",
        _ => {
            LAYOUT_PREFIXES
                .iter()
                .find(|(prefix, _)| base.starts_with(prefix))?
                .1
        }
    };
    Some(exact(group))
}

fn border_conflict(base: &str) -> UtilityConflict {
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
    if base == "border-t"
        || base.starts_with("border-t-") && !base.starts_with("border-transparent")
    {
        return ("border-top", UtilityCertainty::Uncertain);
    }
    if base == "border-r" || base.starts_with("border-r-") {
        return ("border-right", UtilityCertainty::Uncertain);
    }
    if base == "border-b" || base.starts_with("border-b-") {
        return ("border-bottom", UtilityCertainty::Uncertain);
    }
    if base == "border-l" || base.starts_with("border-l-") {
        return ("border-left", UtilityCertainty::Uncertain);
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

fn text_conflict(
    base: &str,
    suffix: &str,
    theme: Option<&BTreeMap<String, Vec<String>>>,
) -> UtilityConflict {
    if matches!(
        base,
        "text-left" | "text-center" | "text-right" | "text-justify" | "text-start" | "text-end"
    ) {
        return exact("text-align");
    }
    if base == "text-ellipsis" || base == "text-clip" {
        return exact("text-overflow");
    }
    if base.starts_with("text-[length:") || base.starts_with("text-[size:") {
        return exact("font-size");
    }
    if base.starts_with("text-[color:") {
        return exact("text-color");
    }
    if let Some(theme) = theme {
        if theme
            .get("text")
            .is_some_and(|keys| keys.iter().any(|key| key == suffix))
        {
            return exact("font-size");
        }
        if theme
            .get("color")
            .is_some_and(|keys| keys.iter().any(|key| key == suffix))
        {
            return exact("text-color");
        }
    }
    if matches!(
        base,
        "text-xs"
            | "text-sm"
            | "text-base"
            | "text-lg"
            | "text-xl"
            | "text-2xl"
            | "text-3xl"
            | "text-4xl"
            | "text-5xl"
            | "text-6xl"
            | "text-7xl"
            | "text-8xl"
            | "text-9xl"
    ) {
        return exact("font-size");
    }
    if base.starts_with("text-[") {
        return ("text-arbitrary", UtilityCertainty::Uncertain);
    }
    exact("text-color")
}

fn font_conflict(base: &str) -> UtilityConflict {
    if matches!(
        base,
        "font-thin"
            | "font-extralight"
            | "font-light"
            | "font-normal"
            | "font-medium"
            | "font-semibold"
            | "font-bold"
            | "font-extrabold"
            | "font-black"
    ) {
        return exact("font-weight");
    }
    exact("font-family")
}

fn typography_conflict(base: &str) -> Option<UtilityConflict> {
    if base.starts_with("leading-") {
        return Some(exact("line-height"));
    }
    if base.starts_with("tracking-") {
        return Some(exact("letter-spacing"));
    }
    if base.starts_with("whitespace-") {
        return Some(exact("white-space"));
    }
    if base == "truncate" {
        return Some(exact("text-overflow"));
    }
    if base.starts_with("underline-offset-") {
        return Some(exact("text-underline-offset"));
    }
    if matches!(
        base,
        "underline" | "overline" | "line-through" | "no-underline"
    ) {
        return Some(exact("text-decoration-line"));
    }
    if base.starts_with("decoration-") {
        return Some(exact("text-decoration"));
    }
    None
}

fn effect_conflict(base: &str) -> Option<UtilityConflict> {
    if base.starts_with("opacity-") {
        return Some(exact("opacity"));
    }
    if base.starts_with("shadow-") || base == "shadow" {
        return Some(("shadow", UtilityCertainty::Uncertain));
    }
    if base.starts_with("transition") {
        return Some(exact("transition"));
    }
    if base.starts_with("duration-") {
        return Some(exact("transition-duration"));
    }
    if base.starts_with("ease-") {
        return Some(exact("transition-timing"));
    }
    if base.starts_with("delay-") {
        return Some(exact("transition-delay"));
    }
    if base.starts_with("animate-") {
        return Some(exact("animation"));
    }
    if matches!(
        base,
        "select-none" | "select-text" | "select-all" | "select-auto"
    ) {
        return Some(exact("user-select"));
    }
    if matches!(base, "appearance-none" | "appearance-auto") {
        return Some(exact("appearance"));
    }
    if base.starts_with("pointer-events-") {
        return Some(exact("pointer-events"));
    }
    if base.starts_with("cursor-") {
        return Some(exact("cursor"));
    }
    if base.starts_with("overflow-x-") {
        return Some(exact("overflow-x"));
    }
    if base.starts_with("overflow-y-") {
        return Some(exact("overflow-y"));
    }
    if base.starts_with("overflow-") {
        return Some(exact("overflow"));
    }
    if base.starts_with("translate-x-") {
        return Some(exact("translate-x"));
    }
    if base.starts_with("translate-y-") {
        return Some(exact("translate-y"));
    }
    if base.starts_with("translate-") {
        return Some(exact("translate"));
    }
    if base.starts_with("rotate-") {
        return Some(exact("rotate"));
    }
    if base.starts_with("scale-x-") {
        return Some(exact("scale-x"));
    }
    if base.starts_with("scale-y-") {
        return Some(exact("scale-y"));
    }
    if base.starts_with("scale-") {
        return Some(exact("scale"));
    }
    if base.starts_with("transform") {
        return Some(exact("transform"));
    }
    if base.starts_with("sr-only") || base.starts_with("not-sr-only") {
        return Some(exact("sr"));
    }
    if base.starts_with("isolate") || base.starts_with("isolation-") {
        return Some(exact("isolation"));
    }
    None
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
