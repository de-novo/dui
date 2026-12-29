//! Rules for places, texts, directions and constraints of views.
use super::*;
mod apple;
mod direction;
mod edges;
const APPLE_PLACES: [&str; 12] = [
    "scenePadding",
    "unclipped",
    "borderType",
    "disabledText",
    "highlightedText",
    "barButtonFont",
    "viewShadow",
    "strokeOutset",
    "marginInsets",
    "naturalSide",
    "languageSide",
    "renderingAttribute",
];
const DIRECTIONS: [&str; 6] = [
    "ownSides",
    "ownOrder",
    "ownColumns",
    "ownPicture",
    "ownOffset",
    "scrollbarSide",
];

/// What a rule gets: itself, the facts that it reads, and readers of the others.
#[derive(Clone, Copy)]
struct Context(Js);
impl Context {
    fn field(self, name: &str) -> Js {
        self.0.field(name)
    }
    fn rule(self, name: &str) -> Js {
        self.field("rule").field(name)
    }
    fn first(self) -> Js {
        at(self.field("read"), 0)
    }
    fn last(self) -> Js {
        entries(self.field("read")).next_back().unwrap_or(NONE)
    }
    fn near(self, name: &str) -> Outcome {
        single(self.field("near"), self.rule(name))
    }
    fn given(self, name: &str) -> Outcome {
        single(self.field("given"), text(name))
    }
    fn around(self, name: &str, reason: &str) -> Outcome {
        pair(self.field("around"), self.rule(name), text(reason))
    }
    fn like(self, name: Js, value: Js) -> Outcome {
        pair(self.field("like"), name, value)
    }
    fn emit(self, value: Js) -> Outcome {
        before(self.like(self.rule("gives"), value)?)
    }
}
fn before(v: Js) -> Outcome {
    Ok(object([("gives", list(&[v]))]))
}
fn after(v: Js) -> Outcome {
    Ok(object([("last", list(&[v]))]))
}
fn issue(reason: &str) -> Outcome {
    Err(missing(text(reason)))
}
fn defaulted(v: Js, other: Js) -> Js {
    if v == NONE { other } else { v }
}
pub(super) fn tables() -> Js {
    let table = |names: &[&str]| rules("visual.rule", NONE, names);
    let places = table(&APPLE_PLACES);
    let margins = list(&[text("marginInsets"), numeric(0.)]);
    set(places, text("marginInsets"), bind("views.view", margins));
    object([
        ("applePlaceRules", places),
        ("transformedColorRules", table(&["transformedColor"])),
        ("directionRules", table(&DIRECTIONS)),
        ("edgeRules", table(&["constraints", "guides", "anchors"])),
    ])
}
fn rule(name: &str, context: Js) -> Outcome {
    let c = Context(context);
    let result = match name {
        "constraints" | "guides" | "anchors" => edges::apply(name, c),
        "ownSides" | "ownOrder" | "ownPicture" | "ownColumns" | "ownOffset" | "scrollbarSide" => {
            direction::apply(name, c)
        }
        _ => apple::apply(name, c),
    }?;
    let edit = text("edit");
    if !has(result, edit) {
        return Ok(result);
    }
    let out = fresh();
    for key in result.fields() {
        if !equal(key, edit) {
            define(out, key, get(result, key))
        }
    }
    let held = list(&[text(name), context, get(result, edit)]);
    set(out, text("change"), bind("visual.change", held));
    Ok(out)
}
pub(super) fn apply(step: &str, held: Js, a: Js) -> Outcome {
    let name = string_value(at(held, 0));
    match step {
        "rule" => rule(&name, a),
        "gray" => Ok(apple::gray(a)),
        "change" => direction::edited(&name, Context(at(held, 1)), at(held, 2), a),
        _ => Err(builtins::failure("Error", "Unknown visual rule")),
    }
}
