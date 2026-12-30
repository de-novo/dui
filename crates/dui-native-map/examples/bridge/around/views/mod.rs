//! Apple view rules. A plan asks for one surrounding fact at a time, and each
//! callback runs once, in the order of the requests.
use super::*;
pub(super) mod choices;
mod written;
fn request(fields: Js) -> Outcome {
    native(object([(
        "observation",
        object([("op", text("appearance")), ("request", fields)]),
    )]))
}
pub(super) fn ask<const N: usize>(action: &str, fields: [(&str, Js); N]) -> Outcome {
    request(spread(object([("action", text(action))]), object(fields)))
}
/// `fill` holds the neighbor of a stroke, which the plan sees as a flag only.
pub(super) fn plan(family: Js, input: Js, context: Js, fill: &mut Option<Js>) -> Outcome {
    let rule = context.field("rule");
    let around = context.field("around");
    let near = context.field("near");
    let given = context.field("given");
    let answers = fresh();
    loop {
        let more = object([("rule", rule), ("answers", answers)]);
        let result = appearance(family, spread(input, more))?;
        if result.yes("error") {
            return Err(missing(result.field("error")));
        }
        let slot = result.field("slot");
        if !truth(slot) {
            return Ok(result);
        }
        let key = written::asked_key(rule, result);
        let value = if result.is("op", "near") {
            let value = single(near, key)?;
            match fill {
                Some(fill) => {
                    *fill = value;
                    if truth(value) {
                        object([("style", boolean(value.yes("style")))])
                    } else {
                        value
                    }
                }
                None => value,
            }
        } else if result.is("op", "take") {
            single(context.field("take"), key)?;
            NONE
        } else if result.is("op", "given") {
            single(given, key)?
        } else {
            pair(around, key, result.field("reason"))?
        };
        set(answers, slot, wrap(value));
    }
}
/// Each row holds the arguments of one `like` call.
fn writes(rows: Js, like: Js) -> Outcome {
    let gives = array();
    for row in entries(rows) {
        let row: Vec<_> = entries(row).collect();
        append(gives, callback(like, &row)?)
    }
    Ok(object([("gives", gives)]))
}
fn last(read: Js) -> Js {
    entries(read).next_back().unwrap_or(NONE)
}
fn view(action: Js, index: Js, context: Js) -> Outcome {
    let rule = context.field("rule");
    let read = context.field("read");
    let take = context.field("take");
    let like = context.field("like");
    let fact = if as_number(index) < 0. {
        last(read)
    } else {
        get(read, index)
    };
    let input = written::input(action, fact);
    let out = plan(text("view"), input, context, &mut None)?;
    if out.yes("take") {
        single(take, get(rule, out.field("take")))?;
    }
    let rows = written::projection(out, rule, input.field("value"));
    if rows == NONE {
        return Ok(fresh());
    }
    writes(rows, like)
}
fn stroke(action: Js, foreground: Js, context: Js) -> Outcome {
    let rule = context.field("rule");
    let source = member(at(context.field("read"), 0), "value")?;
    let take = context.field("take");
    let like = context.field("like");
    let args = written::stroke_args(source);
    let mut fill = Some(NONE);
    let input = object([("action", action), ("value", args)]);
    let out = plan(text("view"), input, context, &mut fill)?;
    if out.yes("take") {
        single(take, rule.field("fill"))?;
    }
    let fill = fill.unwrap_or(NONE);
    writes(
        written::stroke(out, rule, source, args, fill, foreground),
        like,
    )
}
fn effects(context: Js) -> Outcome {
    let rule = context.field("rule");
    let fact = at(context.field("read"), 0);
    let like = context.field("like");
    let result = member(fact, "value")?.field("result").unwrapped();
    if !is_array(result) {
        let path = js_string(fact.field("path"));
        return Err(missing(ask("absent", [("path", path)])?));
    }
    let gives = mapped(result, "result", "map", |_, row| {
        let name = destructured(row, "name")?;
        let value = row.field("value");
        let owner = js_string(rule.field("type"));
        let path = ask("effect", [("owner", owner), ("name", js_string(name))])?;
        pair(like, path, value)
    })?;
    Ok(object([("gives", gives)]))
}
fn screen_edges(context: Js) -> Outcome {
    let rule = context.field("rule");
    let read = context.field("read");
    let given = context.field("around").field("ifGiven");
    let keyboard = single(given, rule.field("keyboard"))?.field("height");
    let keyboard = or(keyboard, numeric(0.));
    let height = as_number(or(keyboard.field("value"), keyboard));
    let endless = boolean(height == f64::INFINITY);
    let fields = [("height", numeric(height)), ("positive_infinity", endless)];
    let out = ask("keyboard", fields)?;
    if out.yes("error") {
        return Err(missing(out.field("error")));
    }
    let value = member(last(read), "value")?;
    let edges = object([("regions", out.field("regions")), ("edges", wrap(value))]);
    let row = pair(context.field("like"), rule.field("gives"), edges)?;
    Ok(object([("gives", list(&[row]))]))
}
fn hidden_in_stack(context: Js) -> Outcome {
    let rule = context.field("rule");
    let read = context.field("read");
    let hidden = equal(member(last(read), "value")?, boolean(true));
    let keeps = hidden && {
        let given = context.field("around").field("ifGiven");
        equal(single(given, rule.field("leaves"))?, boolean(false))
    };
    let fields = [("hidden", boolean(hidden)), ("keeps", boolean(keeps))];
    let out = ask("stack", fields)?;
    if !truth(out) {
        return Ok(object([("gives", read)]));
    }
    let row = triple(context.field("like"), text("model"), NONE, out)?;
    Ok(object([("gives", list(&[row]))]))
}
/// The registry selects which fact each measured rule reads.
pub(super) fn tables() -> Outcome {
    let rules = ask("rules", [])?;
    let (first, latest) = (rules.field("first"), rules.field("latest"));
    let readers = |names: &str, index: Js| {
        let out = fresh();
        for name in entries(rules.field(names)) {
            set(out, name, bind("views.view", list(&[name, index])))
        }
        out
    };
    let sizes = readers("sizes", first);
    set(sizes, text("returnedEffects"), bind("views.effects", NONE));
    let views = readers("views", latest);
    set(views, text("screenEdges"), bind("views.edges", NONE));
    set(views, text("hiddenInStack"), bind("views.stack", NONE));
    let strokes = fresh();
    let foreground = wrap(text("currentcolor"));
    for name in entries(rules.field("strokes")) {
        let held = list(&[name, foreground]);
        set(strokes, name, bind("views.stroke", held))
    }
    let weights = object([("bolderText", bind("views.bolder", first))]);
    Ok(object([
        ("appleFilterRules", readers("filters", latest)),
        ("appleImageRules", readers("images", latest)),
        ("appleSizeRules", sizes),
        ("appleViewRules", views),
        ("appleWeightRules", weights),
        ("appleStrokeRules", strokes),
        ("appleChoices", choices::apple()),
    ]))
}
pub(super) fn apply(name: &str, held: Js, context: Js) -> Outcome {
    if let Some(choice) = name.strip_prefix("choose.") {
        return choices::apply(choice, context);
    }
    match name {
        "tables" => tables(),
        "view" => view(at(held, 0), at(held, 1), context),
        "stroke" => stroke(at(held, 0), at(held, 1), context),
        "effects" => effects(context),
        "edges" => screen_edges(context),
        "stack" => hidden_in_stack(context),
        "bolder" => {
            let rule = written::weight(context.field("rule"));
            let context = spread(context, object([("rule", rule)]));
            view(text("bolderText"), held, context)
        }
        _ => Err(builtins::failure("Error", "Unknown view rule")),
    }
}
