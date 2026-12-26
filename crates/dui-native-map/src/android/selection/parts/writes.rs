//! The rule chooses the target, path, unit and order. A source index is a
//! reference to an observed SDK value, never a copy of its owner or location.
use super::*;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Rule {
    ThemeScope,
    ThemeLink,
    RatioOfPicture,
    ClippedByLevel,
    ScaledByLevel,
    StatePadding,
    OpticalBounds,
    IconSpace,
    StateAnimator,
    Outline,
    ClippedChildren,
    OtherAnchor,
    BarParts,
    SelectorOrder,
    FadingBars,
    FastScroll,
    FastScrollText,
    FastScrollTrack,
    PlainRows,
    FoundLinks,
    FontFile,
    CursorBox,
    LanguageLine,
    BarBackground,
    BarDivider,
    BehindWindow,
    SplitBar,
    RightToLeft,
}

pub(super) fn model(property: &str, value: F) -> F {
    obj([
        ("path", text("model")),
        (
            "model",
            obj([("property", text(property)), ("value", value)]),
        ),
    ])
}

pub(super) fn on(mut fact: F, target: &str) -> F {
    fact.put("on", text(target));
    fact
}

pub(super) fn attr(path: &str, value: F) -> F {
    obj([("path", text(path)), ("value", value)])
}

pub(super) fn dp(path: &str, value: F) -> F {
    let mut fact = attr(path, value);
    fact.put("unit", text("dp"));
    fact
}

pub(super) fn observed(path: &str, index: usize) -> F {
    obj([("path", text(path)), ("source", n(index as f64))])
}

pub(super) fn visible(path: &str, part: &str, shown: bool) -> F {
    on(
        attr(path, text(if shown { "visible" } else { "gone" })),
        part,
    )
}

fn animator_writes(v: &F) -> Option<F> {
    let plan = animator(v)?;
    let mut facts = vec![];
    for (index, (entry, field)) in plan.items().iter().zip(v.at("fields").items()).enumerate() {
        let mut fact = observed(entry.string("path")?, index);
        if yes(entry, "dp") {
            fact.put("unit", text("dp"));
        }
        if yes(field, "state") {
            fact.put("useState", F::Bool(true));
        }
        facts.push(fact);
    }
    Some(F::List(facts))
}

fn theme_scope(v: &F) -> bool {
    let Some(scope) = v.string("scope").filter(|s| !s.is_empty()) else {
        return true;
    };
    v.string("on")
        .and_then(|s| s.strip_prefix(scope))
        .is_some_and(|suffix| suffix.is_empty() || suffix.starts_with('/'))
}

fn theme_link(v: &F) -> F {
    match v.text().and_then(|api| api.strip_prefix("R.attr.")) {
        Some(key) => obj([("key", text(key))]),
        None => obj([]),
    }
}

pub(super) fn resolve(rule: Rule, v: &F) -> Option<F> {
    use Rule::*;
    let path = || v.string("gives");
    match rule {
        ThemeScope => Some(F::Bool(theme_scope(v))),
        ThemeLink => Some(theme_link(v)),
        RatioOfPicture => geometry::ratio(v),
        ClippedByLevel => geometry::clip(v),
        ScaledByLevel => geometry::scale(v),
        StatePadding => geometry::edges(v, false),
        OpticalBounds => geometry::edges(v, true),
        IconSpace => Some(one(on(
            attr(
                path()?,
                text(if yes(v, "reserved") {
                    "invisible"
                } else {
                    "gone"
                }),
            ),
            "icon",
        ))),
        StateAnimator => animator_writes(v),
        Outline => surface::outline(v),
        ClippedChildren => Some(if v.at("clip") == &F::Bool(false) {
            obj([])
        } else {
            one(on(geometry::child_clip(), "child"))
        }),
        OtherAnchor => geometry::anchor(v),
        BarParts => surface::bar_parts(v),
        SelectorOrder => Some(one(on(
            model("zIndex", number(if yes(v, "top") { 1. } else { -1. })),
            "selector",
        ))),
        FadingBars => surface::fade(v),
        FastScroll => Some(one(visible(
            path()?,
            "fastScroll",
            yes(v, "long") && (yes(v, "always") || yes(v, "scrolling")),
        ))),
        FastScrollText => {
            let top = read(Kind::Thumb, v)?;
            if top.has("error") {
                return Some(top);
            }
            Some(one(on(dp(path()?, top), "fastScroll/text")))
        }
        FastScrollTrack => geometry::track(v),
        PlainRows => surface::rows(v),
        FoundLinks => lettering::links(v),
        FontFile => lettering::face(v),
        CursorBox => lettering::cursor(v),
        LanguageLine => lettering::language_line(v),
        BarBackground => surface::background(v),
        BarDivider => surface::divider(v),
        BehindWindow => surface::behind(v),
        SplitBar => Some(one(visible(path()?, "splitBar", yes(v, "narrow")))),
        RightToLeft => Some(one(on(
            if yes(v, "supported") {
                observed(path()?, 0)
            } else {
                attr(path()?, text("ltr"))
            },
            "window",
        ))),
    }
}
