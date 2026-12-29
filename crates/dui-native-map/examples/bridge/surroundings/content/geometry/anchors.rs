//! CoordinatorLayout keeps anchored children within their margins and
//! prefers the requested point over intrinsic sizing at priority 500.
use super::*;
const PARENT: &str = "androidx.coordinatorlayout.widget.CoordinatorLayout";
const BAR: &str = "com.google.android.material.bottomappbar.BottomAppBar";
const BUTTONS: [&str; 2] = [
    "com.google.android.material.floatingactionbutton.FloatingActionButton",
    "com.google.android.material.floatingactionbutton.ExtendedFloatingActionButton",
];
const UNKNOWN: &str = "Its place at the anchor needs the text direction, and margins in dp";
fn declared(v: Js, key: &str) -> Js {
    v.field("attributes")
        .field(&format!("http://schemas.android.com/apk/res-auto {key}"))
}
struct Axis {
    near: &'static str,
    far: &'static str,
    center: &'static str,
    middle: &'static str,
    fills: &'static str,
}
const AXES: [Axis; 2] = [
    Axis {
        near: "left",
        far: "right",
        center: "center-x",
        middle: "center_horizontal",
        fills: "layout_width",
    },
    Axis {
        near: "top",
        far: "bottom",
        center: "center-y",
        middle: "center_vertical",
        fills: "layout_height",
    },
];
fn plus(edge: &str, offset: f64) -> String {
    let mut out = format!("parent.{edge}");
    if offset != 0. && !offset.is_nan() {
        out.push_str(if offset < 0. { " - " } else { " + " });
        out.push_str(&string_value(js_string(numeric(offset.abs()))))
    }
    out
}
impl Axis {
    fn first(&self, direction: Js) -> &str {
        if self.near == "left" && equal(direction, text("rtl")) {
            self.far
        } else {
            self.near
        }
    }
    fn side<'a>(&'a self, gravity: Js, direction: Js, default: &'a str) -> Option<&'a str> {
        let written = if absent(gravity) {
            String::new()
        } else {
            string_value(gravity)
        };
        let has = |k: &str| written.split('|').any(|v| v == k);
        if self.near == "left" {
            for (token, normal) in [("start", "ltr"), ("end", "rtl")] {
                if has(token) {
                    return match string_value(direction).as_str() {
                        d if d == normal => Some(self.near),
                        "ltr" | "rtl" => Some(self.far),
                        _ => None,
                    };
                }
            }
        }
        Some(if has(self.near) {
            self.near
        } else if has(self.far) {
            self.far
        } else if has("center") || has(self.middle) {
            self.center
        } else {
            default
        })
    }
    fn rules(
        &self,
        v: Js,
        margins: Js,
        direction: Js,
        anchor: Option<&str>,
        out: &mut Vec<String>,
    ) -> Option<()> {
        let gravity = literal(v, "layout_gravity");
        let a = as_number(margins.field(self.near));
        let b = as_number(margins.field(self.far));
        let left = plus(self.near, a);
        let right = plus(self.far, -b);
        if let Some(id) = anchor {
            let own = self.side(
                gravity,
                direction,
                if truth(gravity) {
                    self.near
                } else {
                    self.center
                },
            )?;
            let point = self.side(
                declared(v, "layout_anchorGravity"),
                direction,
                self.first(direction),
            )?;
            let edge = if own == self.near {
                self.far
            } else if own == self.far {
                self.near
            } else {
                self.center
            };
            out.push(format!("{edge} = #{id}.{point} @500"));
            out.push(format!("{} >= {left}", self.near));
            out.push(format!("{} <= {right}", self.far));
        } else {
            let side = self.side(gravity, direction, self.first(direction))?;
            let value = lookup(v, self.fills).field("value");
            let fills = equal(value, text("match_parent")) || equal(value, text("fill_parent"));
            if side == self.near || fills {
                out.push(format!("{} = {left}", self.near))
            }
            if side == self.far || fills {
                out.push(format!("{} = {right}", self.far))
            }
            if side == self.center && !fills {
                out.push(format!(
                    "{} = {}",
                    self.center,
                    plus(self.center, (a - b) / 2.)
                ))
            }
        }
        Some(())
    }
}
fn place(map: Js, i: u32, v: Js, direction: Js, anchor: Option<&str>) -> Outcome {
    let margins = siblings::margins(siblings::Reader::Element(v), direction)?;
    let mut rules = Vec::new();
    let known = AXES.iter().all(|axis| {
        axis.rules(v, margins, direction, anchor, &mut rules)
            .is_some()
    }) && !rules
        .iter()
        .any(|r| r.contains("NaN") || r.contains("undefined"));
    let from = lookup(v, "layout_width").field("from");
    if truth(from) {
        put(
            map,
            i,
            object([
                ("from", from),
                if known {
                    ("text", text(&rules.join(", ")))
                } else {
                    ("reason", text(UNKNOWN))
                },
            ]),
        )?;
    }
    Ok(NONE)
}
pub(super) fn views(elements: Js, directions: Js, types: Js) -> Outcome {
    let constraints = callback(port("map"), &[])?;
    let bar = callback(port("map"), &[])?;
    for (i, v) in populated(elements) {
        let parent = v.field("parent");
        if !get(elements, parent).is("tag", PARENT) {
            continue;
        }
        let Some(key) = id(declared(v, "layout_anchor")) else {
            continue;
        };
        let Some((other, anchor)) = populated(elements).find(|(_, a)| {
            equal(a.field("parent"), parent) && id(literal(*a, "id")).as_ref() == Some(&key)
        }) else {
            continue;
        };
        if other == i {
            continue;
        }
        if equal(at(types, other), text(BAR))
            && BUTTONS.iter().any(|t| equal(at(types, i), text(t)))
        {
            put(bar, i, numeric(f64::from(other)))?;
            continue;
        }
        let direction = get(directions, parent);
        place(constraints, i, v, direction, Some(&key))?;
        place(constraints, other, anchor, direction, None)?;
    }
    Ok(object([("constraints", constraints), ("inBar", bar)]))
}
