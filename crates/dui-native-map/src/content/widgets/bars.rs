//! Interpret scroll behavior in physical pixels before applying declared
//! bar dimensions in dp. A value between stable states stays unresolved.
use super::{
    F, Tree, has, last, merge, name, pair, pushed, reported, text, windows::length, with_args,
    without, word,
};
use crate::foundation::number::six_decimals;

struct Position {
    moved: f64,
    limit: Option<f64>,
    gone: f64,
    share: Option<f64>,
}

fn first<'a>(args: &'a F, names: &F) -> Option<&'a F> {
    names
        .items()
        .iter()
        .filter_map(F::text)
        .find_map(|k| args.field(k))
}

fn position(state: &F, rule: &F) -> Result<Position, String> {
    let class = name(state);
    let given = state.at("arguments");
    for (k, _) in given.pairs() {
        if !rule
            .pairs()
            .iter()
            .any(|(field, names)| field != "classes" && has(names, k))
        {
            return Err(format!("The argument {k} of {class} is not converted"));
        }
    }
    let read = |key: &str| {
        first(given, rule.at(key))
            .map(|v| {
                v.number()
                    .ok_or_else(|| format!("The position in {class} is not a number"))
            })
            .transpose()
    };
    Ok(Position {
        moved: read("moved")?.unwrap_or_default(),
        limit: read("limit")?,
        gone: read("gone")?.unwrap_or_default(),
        share: read("share")?,
    })
}

fn dp(value: &F) -> Option<f64> {
    if value.string("unit").unwrap_or("dp") == "dp" {
        value.at("value").number()
    } else {
        None
    }
}

fn px(value: f64) -> F {
    length(six_decimals(value) + 0., "px")
}

fn number(view: &mut F, k: &str) {
    let gives = view.at("gives");
    let nums = merge(gives.at("numbers"), &F::object([(k, F::numeric(1.))]));
    view.put("gives", merge(gives, &F::object([("numbers", nums)])))
}

fn height(view: &mut F, h: f64) {
    pushed(view, "declares", pair("height", px(h.max(0.))));
    pushed(view, "declares", pair("minHeight", px(0.)))
}

fn given(mut view: F, rule: &F) -> F {
    if !matches!(rule.string("does"), Some("lower" | "rows")) {
        return view;
    }
    let mut args = merge(view.at("arguments"), &F::Null);
    if let Some(h) = dp(args.at("expandedHeight")) {
        height(&mut view, h);
        args.assign("expandedHeight", None)
    }
    let align = word(args.at("titleHorizontalAlignment"));
    if align == "CenterHorizontally" {
        if rule.string("does") == Some("rows") {
            number(&mut view, "centered")
        } else {
            let gives = merge(
                view.at("gives"),
                &F::object([("variant", text("centered"))]),
            );
            view.put("gives", gives)
        }
    }
    if matches!(align, "Start" | "CenterHorizontally") {
        args.assign("titleHorizontalAlignment", None)
    }
    view.put("arguments", args);
    view
}

fn move_out(view: &mut F, rule: &F, behavior: &F, moved: f64) -> Result<(), String> {
    let class = last(name(view));
    let side = word(behavior.at("exitDirection"));
    let [axis, sign] = rule.at("sides").at(side).items() else {
        return Err(format!("The side to which {class} leaves is not known"));
    };
    let axis = axis.text().unwrap_or_default();
    let direction = view.at("environment").string("layoutDirection");
    if axis == "x" && direction.is_none() {
        return Err(format!(
            "The side to which {class} leaves needs the layout direction, and the surroundings do not include it"
        ));
    }
    let sign = sign.number().unwrap_or_default()
        * if axis == "x" && direction == Some("rtl") {
            -1.
        } else {
            1.
        };
    let mut slides = F::object([("x", px(0.)), ("y", px(0.))]);
    slides.put(axis, px(sign * moved));
    view.put("slides", slides);
    Ok(())
}

fn clip(view: &mut F, way: f64) {
    let size = |v: f64| {
        F::object([
            ("value", F::numeric(six_decimals(v) + 0.)),
            ("unit", text("px")),
        ])
    };
    let inset = F::object([
        ("top", size(-way)),
        ("right", size(0.)),
        ("bottom", size(0.)),
        ("left", size(0.)),
    ]);
    let shape = F::object([("shape", F::object([("inset", inset)]))]);
    let cut = F::object([("kind", text("clipShape")), ("clips", F::List(vec![shape]))]);
    pushed(view, "declares", pair("marginTop", px(way)));
    pushed(view, "declares", pair("clipShape", cut))
}

fn collapse(view: &mut F, bar: &F, position: Position, density: Option<f64>) -> Result<(), String> {
    let args = view.at("arguments");
    let class = last(name(view));
    let exposed = if position.moved != 0. && Some(position.moved) == position.limit {
        1.
    } else if let Some(share) = position.share {
        share
    } else if position.moved == 0. {
        0.
    } else {
        let h = |k: &str, usual: &str| {
            args.field(k)
                .map_or_else(|| bar.at(usual).number(), dp)
                .ok_or_else(|| format!("The height of the bar {class} is not a length in dp"))
        };
        let small = h("collapsedHeight", "collapsed")?;
        let large = h(
            "expandedHeight",
            if bar.has("subtitled") && args.has("subtitle") {
                "subtitled"
            } else {
                "height"
            },
        )?;
        let scale=density.ok_or_else(||format!("The bar {class} counts in pixels of the screen, and the surroundings do not include its density"))?;
        -position.moved / scale / (large - small)
    };
    if exposed <= 0. {
        return Ok(());
    }
    if exposed < 1. {
        return Err(format!(
            "The bar {class} is between its two heights, where it does not stay"
        ));
    }
    let mut rest = without(args, &["expandedHeight", "collapsedHeight"]);
    rest.assign("expandedHeight", args.field("collapsedHeight"));
    view.put("arguments", rest);
    view.put("type", bar.at("as").clone());
    number(view, "scrolled");
    Ok(())
}

fn apply(view: &mut F, bar: &F, behavior: &F, p: Position) -> Result<(), String> {
    let class = last(name(view)).to_owned();
    let density = view
        .at("environment")
        .at("density")
        .number()
        .filter(|v| *v > 0.);
    let scale = || {
        density.ok_or_else(||format!("The bar {class} counts in pixels of the screen, and the surroundings do not include its density"))
    };
    let size = |view: &F| {
        view.at("arguments")
            .field("expandedHeight")
            .map_or_else(|| bar.at("height").number(), dp)
            .ok_or_else(|| format!("The height of the bar {class} is not a length in dp"))
    };
    let moved = p.moved;
    let way = moved.max(p.limit.unwrap_or(f64::NEG_INFINITY));
    match bar.string("does").unwrap_or_default() {
        "rows" => return collapse(view, bar, p, density),
        "out" if moved != 0. => move_out(view, bar, behavior, moved / scale()?)?,
        "below" if moved != 0. || p.share.unwrap_or_default() != 0. => {
            let height = size(view)?;
            let y = if let Some(share) = p.share {
                -share * height
            } else {
                way / scale()?
            };
            pushed(
                view,
                "declares",
                pair("marginBottom", px(y.max(-height).min(0.))),
            )
        }
        "lower" if moved != 0. || p.gone != 0. => {
            let scale = scale()?;
            let h = size(view)?;
            if p.gone.abs() / (h * scale) > 0.01 {
                number(view, "scrolled")
            }
            if moved != 0. {
                view.put(
                    "arguments",
                    without(view.at("arguments"), &["expandedHeight"]),
                );
                height(view, h + moved / scale);
                for k in ["overflowX", "overflowY"] {
                    pushed(
                        view,
                        "declares",
                        pair(
                            k,
                            F::object([("kind", text("keyword")), ("value", text("hidden"))]),
                        ),
                    )
                }
            }
        }
        "away" if moved != 0. || p.gone != 0. => {
            let scale = scale()?;
            if bar.has("colored")
                && -p.gone / (bar.at("height").number().unwrap_or_default() * scale) > 0.01
            {
                number(view, "scrolled");
                if let Some(k) = bar.string("inside")
                    && let Some(mut inner) = view.at("arguments").field(k).cloned()
                {
                    number(&mut inner, "scrolled");
                    view.put(
                        "arguments",
                        merge(view.at("arguments"), &F::object([(k, inner)])),
                    )
                }
            }
            if moved != 0. {
                clip(view, (way + 0.5).floor() / scale)
            }
        }
        _ => {}
    }
    Ok(())
}

impl Tree<'_> {
    pub(super) fn moved_bar(&self, item: &F) -> Option<F> {
        let rules = self.rules.field("movedBars")?;
        let bars = rules.at("bars");
        let bar = bars.field(last(name(item)))?;
        let arg = rules.string("argument")?;
        let behavior = item.at("arguments").at(arg);
        if !behavior.is_object() {
            return Some(given(item.clone(), bar));
        }
        let mut out = with_args(item, without(item.at("arguments"), &[arg]));
        let args = behavior.at("arguments");
        let find = |v: &F| {
            rules
                .at("states")
                .items()
                .iter()
                .find(|r| has(r.at("classes"), last(name(v))))
        };
        if let Some(state) =
            first(args, rules.at("holders")).or_else(|| find(behavior).map(|_| behavior))
        {
            let pos = find(state)
                .ok_or_else(|| {
                    format!(
                        "The state of the scroll behavior of {} is not known",
                        name(item)
                    )
                })
                .and_then(|rule| position(state, rule));
            if let Err(msg) = pos.and_then(|p| apply(&mut out, bar, args, p)) {
                out = reported(out, msg)
            }
        }
        let next = bars.at(last(name(&out)));
        Some(given(out, next))
    }
}

pub(super) fn slide(item: &F, style: &F) -> Vec<F> {
    let Some(slides) = item.field("slides") else {
        return vec![];
    };
    let mut translation = F::object([]);
    for k in ["x", "y"] {
        translation.put(k, without(slides.at(k), &["kind"]))
    }
    let mut ops = vec![F::object([("translate", translation)])];
    if let Some(found) = style
        .items()
        .iter()
        .rev()
        .find(|v| v.string("property") == Some("transform"))
    {
        ops.extend_from_slice(found.at("value").at("operations").items())
    }
    vec![pair(
        "transform",
        F::object([("kind", text("transforms")), ("operations", F::List(ops))]),
    )]
}
