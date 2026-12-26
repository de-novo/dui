//! Android drawable bounds, visibility and state of individual view parts.
use super::*;
mod geometry;
mod lettering;
mod surface;
#[cfg(test)]
mod tests;
mod writes;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Write(writes::Rule),
    Clip,
    Scale,
    Padding,
    Optical,
    Outline,
    Popup,
    Bar,
    LongList,
    Thumb,
    Font,
    Language,
    Animator,
    Links,
    Cursor,
    Track,
}
fn start(flags: &[&str], horizontal: bool, room: f64, own: f64) -> f64 {
    let (near, far) = if horizontal {
        (&["left", "start"][..], &["right", "end"][..])
    } else {
        (&["top"][..], &["bottom"][..])
    };
    if near.iter().any(|x| flags.contains(x)) {
        0.
    } else if far.iter().any(|x| flags.contains(x)) {
        room - own
    } else {
        (room - own) / 2.
    }
}
fn drawable(v: &F, clip: bool) -> Option<F> {
    const FULL: f64 = 10000.;
    let bounds = v.at("bounds");
    let level = v.at("level").number()?;
    let flags: Vec<_> = words(v.string("gravity")?).collect();
    let axes: Vec<_> = words(v.string("axes").unwrap_or_default()).collect();
    let length = |side: &str, axis: &str| -> Option<f64> {
        let room = bounds.at(side).number()?;
        if clip {
            return Some(if axes.contains(&axis) {
                room * level / FULL
            } else {
                room
            });
        }
        let least = v.at("least").at(side).number()?;
        Some(room - ((room - least) * (FULL - level) * v.at(side).number()? / FULL).trunc())
    };
    let width = length("width", "horizontal")?;
    let height = length("height", "vertical")?;
    let w = bounds.at("width").number()?;
    let h = bounds.at("height").number()?;
    let x = start(&flags, true, w, width);
    let y = start(&flags, false, h, height);
    Some(if clip {
        obj([
            ("top", n(y)),
            ("right", n(w - (x + width))),
            ("bottom", n(h - (y + height))),
            ("left", n(x)),
        ])
    } else {
        obj([
            ("layout_x", n(x)),
            ("layout_y", n(y)),
            ("layout_width", n(width)),
            ("layout_height", n(height)),
        ])
    })
}
fn padding(v: &F, optical: bool) -> Option<F> {
    let states = v.at("states").items();
    let sides = ["Left", "Top", "Right", "Bottom"];
    let side = |item: &F, k: &str| -> Result<F, F> {
        let raw = item.at(&k.to_lowercase());
        if raw == &F::Null && !item.has(&k.to_lowercase()) {
            return Ok(n(0.));
        }
        raw.number()
            .map(|x| n(if optical { -x } else { x }))
            .ok_or_else(|| {
                error(&format!(
                    "{} is not one number",
                    if optical {
                        k.to_owned()
                    } else {
                        k.to_lowercase()
                    }
                ))
            })
    };
    let mut all = vec![];
    if yes(v, "variable") || optical {
        for item in states {
            let mut row = obj([]);
            for k in sides {
                match side(item, k) {
                    Ok(x) => row.put(k, x),
                    Err(e) => return Some(e),
                }
            }
            all.push(row);
        }
    } else {
        let mut row = obj([]);
        for k in sides {
            let mut widest = f64::NEG_INFINITY;
            for item in states {
                match side(item, k) {
                    Ok(x) => widest = widest.max(x.number()?),
                    Err(e) => return Some(e),
                }
            }
            if states.is_empty() {
                return Some(error("left is not one number"));
            }
            row.put(k, n(widest));
        }
        all.push(row);
    }
    Some(F::List(all))
}
fn font(v: &F) -> Option<F> {
    let style: Vec<_> = words(v.string("style")?).collect();
    let weight = if v.has("weight") {
        v.at("weight").number().unwrap_or(f64::NAN)
    } else if style.contains(&"bold") {
        700.
    } else {
        400.
    };
    let italic = style.contains(&"italic");
    let mut best = None;
    for (i, file) in v.at("files").items().iter().enumerate() {
        if !yes(file, "present") {
            continue;
        }
        let distance = (file.at("weight").number().unwrap_or(f64::NAN) - weight).abs() / 100.
            + if yes(file, "italic") == italic {
                0.
            } else {
                2.
            };
        if best.is_none_or(|(_, old)| distance < old) {
            best = Some((i, distance));
        }
    }
    if let Some((i, _)) = best {
        pos(i)
    } else {
        Some(error("The facts do not include the file of the font"))
    }
}
fn language(v: &F) -> Option<F> {
    let [a, b] = v.at("own").items() else {
        return None;
    };
    let [c, d] = v.at("locale").items() else {
        return None;
    };
    let up = (c.number()? - a.number()?).max(0.);
    let down = (d.number()? - b.number()?).max(0.);
    if up + down == 0. {
        return Some(obj([]));
    }
    let height = (a.number()? + b.number()? + up + down) / v.at("size").number()?;
    Some(obj([
        (
            "lineStrutLineHeight",
            if height.is_finite() {
                n(round(height))
            } else {
                text(js_text(height))
            },
        ),
        ("lineStrutLeadingDistribution", n(round(up / (up + down)))),
        ("lineStrutLeading", n(0.)),
    ]))
}
pub(super) fn read(kind: Kind, v: &F) -> Option<F> {
    use self::Kind::*;
    let num = |k: &str| v.at(k).number();
    match kind {
        Write(rule) => writes::resolve(rule, v),
        Clip => drawable(v, true),
        Scale => drawable(v, false),
        Padding => padding(v, false),
        Optical => padding(v, true),
        Font => font(v),
        Language => language(v),
        Outline => Some(
            if yes(v, "corners") || v.string("shape") != Some("rectangle") {
                error(
                    "The shadow follows the bounds of the view and its background another outline, for which the model has one",
                )
            } else {
                obj([])
            },
        ),
        Popup => Some(obj([
            ("layout_x", n(num("left")? - num("x")?)),
            ("layout_y", n(num("bottom")? - num("y")?)),
            ("layout_width", n(num("right")? - num("left")?)),
        ])),
        Bar => {
            let flags: Vec<_> = words(v.string("flags")?).collect();
            Some(F::List(
                v.at("flagsOf")
                    .items()
                    .iter()
                    .map(|k| {
                        text(if flags.contains(&k.text().unwrap_or_default()) {
                            "visible"
                        } else {
                            "gone"
                        })
                    })
                    .collect(),
            ))
        }
        LongList => Some(F::Bool(num("items")? / num("shown")? >= num("pages")?)),
        Thumb => {
            let half = num("height")? / 2.;
            let middle = num("middle")?;
            let wanted = match v.string("position") {
                Some("atThumb") => middle,
                Some("aboveThumb") => middle - half,
                Some("floating") => 0.,
                _ => {
                    return Some(error(
                        "The place of the text is not one of atThumb, aboveThumb and floating",
                    ));
                }
            };
            Some(n(wanted.max(half).min(num("list")? - half) - half))
        }
        Track => Some(match v.string("place") {
            Some("inside") => F::Bool(false),
            Some("midpoint") => F::Bool(true),
            _ => error("The place of the handle is not one of midpoint and inside"),
        }),
        Links => {
            let flags: Vec<_> = words(v.string("flags")?).collect();
            if flags.contains(&"none") {
                return Some(F::Bool(false));
            }
            if !v.has("kinds") {
                return Some(F::Bool(true));
            }
            let count = v
                .at("kinds")
                .items()
                .iter()
                .filter(|x| flags.contains(&"all") || x.text().is_some_and(|s| flags.contains(&s)))
                .count();
            pos(count)
        }
        Animator => animator(v),
        Cursor => Some(
            if v.string("drawable") != Some("shape") || !yes(v, "solid") {
                error("The text cursor is a picture, and the model has a cursor of one color")
            } else {
                obj([])
            },
        ),
    }
}

fn animator(v: &F) -> Option<F> {
    let mut plans = vec![];
    for field in v.at("fields").items() {
        let k = field.string("key")?;
        let name = v.at("properties").string(k).unwrap_or(k);
        plans.push(obj([
            ("path", text(format!("R.attr.{name}"))),
            (
                "dp",
                F::Bool(
                    yes(field, "numeric") && (k.contains("elevation") || k.contains("translation")),
                ),
            ),
        ]));
    }
    Some(F::List(plans))
}
