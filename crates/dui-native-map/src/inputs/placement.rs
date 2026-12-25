//! Relative placement of a popup, a follower, or an indicator.
//! The element supplies direction and the already resolved surrounding facts.
//! Distances here are logical pixels. Percentages refer to an anchor or box.
use super::{ElementInputs, F, shapes::keyword};
use crate::foundation::number::{js_text, six_decimals as tidy};
use serde::Deserialize;
use serde_json::{Value as V, json};
use std::sync::LazyLock;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Defaults {
    siblings: V,
    menu_padding: f64,
    badge_size: f64,
    badge_offset: f64,
    badge_drop: f64,
    popover_arrow: f64,
}

static DEFAULTS: LazyLock<serde_json::Result<Defaults>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../rules/native-placement.v1.json"))
});

pub fn siblings() -> Option<&'static V> {
    Some(&DEFAULTS.as_ref().ok()?.siblings)
}

pub fn pixels(v: &V) -> Option<f64> {
    if let Some(n) = v.as_f64() {
        return Some(n);
    }
    if v.get("unit").is_some() && !matches!(v["unit"].as_str(), Some("dp" | "px")) {
        return None;
    }
    v["value"].as_f64()
}

fn either<'a>(v: &'a V, k: &str, other: &str) -> &'a V {
    v.get(k).filter(|v| !v.is_null()).unwrap_or(&v[other])
}

fn length(n: f64) -> V {
    json!({"kind":"length","value":n,"unit":"dp"})
}

fn dimension(n: f64, unit: &str) -> V {
    json!({"kind":"dimension","value":tidy(n),"unit":unit})
}

fn sum(terms: Vec<V>) -> V {
    json!({"kind":"lengthExpression","expression":{"kind":"sum","terms":terms}})
}

fn half(factor: f64, side: &str) -> V {
    json!({"kind":"product","factors":[{"kind":"number","value":factor},{"kind":"anchor","size":true,"side":side}]})
}

fn write(property: &str, value: V) -> V {
    json!({"property":property,"value":value})
}

fn absolute() -> V {
    write("position", keyword("absolute".into()))
}

pub(super) fn read(kind: &str, v: &V, o: &V, element: &ElementInputs) -> Option<V> {
    let horizontal = o["axis"] == "x";
    Some(match kind {
        "quarterTurns" => {
            let n = v.as_f64()?;
            if n.fract() != 0. {
                return None;
            }
            json!({"kind":"number","value":n.rem_euclid(4.)})
        }
        "strokeAlign" if (-1.0..=1.).contains(&v.as_f64()?) => json!({"kind":"number","value":v}),
        "offsetPart" => {
            let axis = o["axis"].as_str()?;
            let n = pixels(either(v, axis, if axis == "dx" { "x" } else { "y" }))?;
            length(tidy(n + o.get("plus").map_or(Some(0.), V::as_f64)?))
        }
        "reservedMargin" => {
            let sides = if horizontal {
                [either(v, "left", "start"), either(v, "right", "end")]
            } else {
                [&v["top"], &v["bottom"]]
            };
            let [Some(a), Some(b)] = sides.map(pixels) else {
                return None;
            };
            if a < 0. || b < 0. {
                return None;
            }
            sum(vec![dimension(100., "percent"), dimension(-a - b, "px")])
        }
        "popoverRoom" => {
            if v.as_bool()? {
                return Some(keyword("none".into()));
            }
            let arrow = match element.siblings.get("arrow") {
                Some(f) => pixels(if f.get("unit").is_some() {
                    f
                } else {
                    &f["value"]
                })?,
                None => DEFAULTS.as_ref().ok()?.popover_arrow,
            };
            let mut terms = vec![dimension(100., "percent"), dimension(-arrow, "px")];
            if horizontal {
                terms.push(half(0.5, "width"))
            }
            sum(terms)
        }
        _ => return None,
    })
}

#[derive(Clone, Copy, Default)]
struct Point {
    x: f64,
    y: f64,
}

impl Point {
    fn offset(v: &V) -> Option<Self> {
        Some(Self {
            x: pixels(either(v, "dx", "x"))?,
            y: pixels(either(v, "dy", "y"))?,
        })
    }

    fn alignment(v: &V, rtl: bool) -> Option<Self> {
        let x = if let Some(start) = v["start"].as_f64() {
            if rtl { -start } else { start }
        } else {
            v["x"].as_f64()?
        };
        Some(Self {
            x: (x + 1.) / 2.,
            y: (v["y"].as_f64()? + 1.) / 2.,
        })
    }

    fn margins(self, rtl: Option<bool>) -> Option<Vec<V>> {
        if self.x != 0. && rtl.is_none() {
            return None;
        }
        let start = if rtl == Some(true) { -self.x } else { self.x };
        Some(vec![
            write("marginTop", length(self.y)),
            write("marginBottom", length(-self.y)),
            write("marginStart", length(start)),
            write("marginEnd", length(-start)),
        ])
    }
}

fn anchor(share: f64, moved: f64, rtl: bool, fallback: Option<f64>) -> V {
    let percent = tidy((if rtl { 1. - share } else { share }) * 100.);
    let mut point = json!({"kind":"anchor","side":format!("{}%",js_text(percent))});
    if let Some(n) = fallback {
        point["fallback"] = dimension(n, "px")
    }
    let mut terms = vec![point];
    if moved != 0. {
        terms.push(dimension(moved, "px"))
    }
    sum(terms)
}

fn follower(parts: &V, rtl: bool) -> Option<Vec<V>> {
    let origin = json!({"x":-1,"y":-1});
    let align = |key: &str| Point::alignment(parts.get(key).unwrap_or(&origin), rtl);
    let target = align("target")?;
    let follow = align("follower")?;
    let moved = parts
        .get("offset")
        .or_else(|| parts.get("linked"))
        .map_or(Some(Point::default()), Point::offset)?;
    let fallback = parts
        .get("unlinked")
        .map_or(Some(Point::default()), Point::offset)?;
    let shown = parts.get("shown").map_or(Some(true), V::as_bool)?;
    let visibility = if shown { "always" } else { "anchor-valid" };
    let mut out = vec![
        absolute(),
        write(
            "left",
            anchor(target.x, moved.x, rtl, Some(fallback.x - moved.x)),
        ),
        write(
            "top",
            anchor(target.y, moved.y, false, Some(fallback.y - moved.y)),
        ),
        write("placementVisibility", keyword(visibility.into())),
    ];
    if follow.x != 0. || follow.y != 0. {
        let pct = |n: f64| json!({"value":tidy(-n*100.),"unit":"percent"});
        let by = json!({"x":pct(follow.x),"y":pct(follow.y)});
        out.push(write(
            "transform",
            json!({"kind":"transforms","operations":[{"translate":by}]}),
        ))
    }
    Some(out)
}

// A submenu beside its button aligns its first row with the button.
// Under a menu bar it opens below, just like a top-level menu.
fn menu(parts: &V, rtl: bool, submenu: Option<&F>, ctx: &ElementInputs) -> Option<Vec<V>> {
    let mut alignment = json!({"start":-1,"y":1});
    let mut shift = Point::default();
    if let Some(f) = submenu {
        let padding = ctx.siblings.get("padding").and_then(|v| v.get("value"));
        if f.string("container") == Some("MenuBar") {
            shift.x = -padding.map_or(Some(0.), |p| pixels(either(p, "start", "left")))?
        } else {
            alignment = json!({"start":1,"y":-1});
            shift.y = -padding.map_or(Some(DEFAULTS.as_ref().ok()?.menu_padding), |p| {
                pixels(&p["top"])
            })?
        }
    }
    let alignment = parts.get("alignment").unwrap_or(&alignment);
    let at = Point::alignment(alignment, rtl)?;
    let by = parts
        .get("offset")
        .or_else(|| parts.get("submenu"))
        .map_or(Some(Point::default()), Point::offset)?;
    let x = if rtl && !alignment["start"].is_number() {
        -(by.x + shift.x)
    } else {
        by.x + shift.x
    };
    Some(vec![
        write(
            if rtl { "right" } else { "left" },
            anchor(at.x, x, rtl, None),
        ),
        write("top", anchor(at.y, by.y + shift.y, false, None)),
        write("placementFallbacks", keyword("flip-block".into())),
    ])
}

fn badge(parts: &V, rtl: bool, ctx: &ElementInputs) -> Option<Vec<V>> {
    let d = DEFAULTS.as_ref().ok()?;
    let at = Point::alignment(
        parts.get("alignment").unwrap_or(&json!({"start":1,"y":-1})),
        rtl,
    )?;
    let default = Point {
        x: if rtl { -d.badge_offset } else { d.badge_offset },
        y: -d.badge_offset,
    };
    let by = parts.get("offset").map_or(Some(default), Point::offset)?;
    let size = ctx
        .siblings
        .get("size")
        .map_or(Some(d.badge_size), |s| pixels(&s["value"]))?;
    let place =
        |share: f64, n: f64| sum(vec![dimension(share * 100., "percent"), dimension(n, "px")]);
    let translation = json!({"x":{"value":0,"unit":"px"},"y":{"value":-50,"unit":"percent"}});
    Some(vec![
        absolute(),
        write("left", place(at.x, by.x - size * at.x)),
        write("top", place(at.y, by.y + d.badge_drop)),
        write(
            "transform",
            json!({"kind":"transforms","operations":[{"translate":translation}]}),
        ),
    ])
}

fn direction(name: &str) -> Option<bool> {
    match name {
        "ltr" => Some(false),
        "rtl" => Some(true),
        _ => None,
    }
}

pub(super) fn group(kind: &str, entries: &[F], ctx: &ElementInputs) -> Option<Vec<V>> {
    if kind == "scrollbarMargins" {
        return scrollbar(entries, ctx);
    }
    let mut parts = json!({});
    let mut rtl = ctx.direction.as_deref().and_then(direction);
    let mut submenu = None;
    for e in entries {
        let f = e.at("fact");
        let key = e.at("rule").string("part")?;
        if key == "submenu" && submenu.is_none() {
            submenu = Some(f)
        }
        if f.at("value") != &F::Null {
            parts[key] = f.at("value").to_json()
        }
        rtl = f.string("direction").and_then(direction).or(rtl)
    }
    match kind {
        "boxOffset" if parts.get("whole").is_some() => Point::offset(&parts["whole"])?.margins(rtl),
        "boxOffset" => {
            let n = |key: &str| parts.get(key).map_or(Some(0.), pixels);
            Point {
                x: n("x")?,
                y: n("y")?,
            }
            .margins(Some(false))
        }
        "followerLink" => follower(&parts, rtl.unwrap_or_default()),
        "menuPoint" => menu(&parts, rtl?, submenu, ctx),
        "badgePoint" => badge(&parts, rtl?, ctx),
        "tooltipGap" => {
            let gap = pixels(&entries.last()?.at("fact").at("value").to_json())?;
            let offset = sum(vec![dimension(gap, "px"), half(-0.5, "height")]);
            Some(vec![
                write("marginTop", offset.clone()),
                write("marginBottom", offset),
            ])
        }
        _ => None,
    }
}

fn scrollbar(entries: &[F], ctx: &ElementInputs) -> Option<Vec<V>> {
    let last = |part: &str| {
        entries
            .iter()
            .rev()
            .find(|e| e.at("rule").string("part") == Some(part))
            .map(|e| e.at("fact"))
    };
    let n = |key: &str| {
        let Some(f) = last(key) else { return Some(0.) };
        if f.string("unit") != Some("dp") {
            return None;
        }
        f.at("value").number()
    };
    let padding = last("padding")
        .map(|f| f.at("value").to_json())
        .unwrap_or_default();
    let edge = ctx.siblings.get("orientation")?["value"].as_str()?;
    let ends = match edge {
        "left" | "right" => ["top", "bottom"],
        "top" | "bottom" => ["left", "right"],
        _ => return None,
    };
    let dir = ctx
        .direction
        .as_deref()
        .or(entries.first()?.at("fact").string("direction"))
        .and_then(direction);
    let amount = |side: &str, margin: f64| {
        Some(
            margin
                + padding
                    .get(side)
                    .filter(|v| !v.is_null())
                    .map_or(Some(0.), pixels)?,
        )
    };
    for edge in ["top", "right", "bottom", "left"] {
        amount(edge, 0.)?;
    }
    let pair = [amount(ends[0], n("main")?)?, amount(ends[1], n("main")?)?];
    if dir.is_none() && (ends[0] == "top" || pair[0] != pair[1]) {
        return None;
    }
    let start = if dir == Some(true) { "right" } else { "left" };
    let inset = |side: &str, n: f64| {
        let suffix = match side {
            "top" => "Top",
            "bottom" => "Bottom",
            s if s == start => "Start",
            _ => "End",
        };
        write(&format!("scrollbarInset{suffix}"), length(tidy(n)))
    };
    Some(vec![
        inset(edge, amount(edge, n("cross")?)?),
        inset(ends[0], pair[0]),
        inset(ends[1], pair[1]),
    ])
}
