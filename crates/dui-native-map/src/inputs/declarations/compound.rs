//! Bind one write at a time. A failed write must stop the host before it
//! observes later siblings or tries to serialize unused SDK objects.
use super::{F, catalog, number, text, winners, yes};
use crate::{inputs::INPUTS, resolution::Action};

fn step(value: F) -> F {
    F::object([("step", value)])
}

// Android readers can interpret explicit nil as a reset. They must get
// the opportunity to read it before the generic missing-argument rule.
fn reads_nil(write: &F) -> bool {
    let kind = write.at("kind").to_json();
    serde_json::from_value::<crate::android::Kind>(kind.clone()).is_ok()
        || serde_json::from_value::<crate::android::selection::View>(kind).is_ok()
}

pub(super) fn bind(v: &F) -> Option<F> {
    let input = v.string("input")?;
    let rule = catalog::lookup(input)?;
    let index = number(v.at("index"))?;
    if index < 0. || index.fract() != 0. {
        return None;
    }
    let declared = rule.writes.as_ref()?.get(index as usize)?;
    let mut selection = F::object([("input", text(input)), ("index", F::numeric(index))]);
    let mut component = false;
    if let Some(by) = declared.field("by") {
        let mut observation = v.field("sibling")?.clone();
        observation.put("by", by.clone());
        observation.put("target", text(&rule.input));
        if let Some(key) = by.string("input") {
            observation.assign("gap", INPUTS.as_ref().ok()?.gaps.get(key));
        }
        let choice = Action::Choose.read(&observation)?;
        if choice.string("status") == Some("inert") {
            return Some(step(choice));
        }
        selection.put("choice", choice.field("key")?.clone());
        component = yes(&choice, "component");
    }
    let write = catalog::selected(rule, &selection)?;
    let mut request = v.clone();
    request.put("write", write.clone());
    if write.has("mirrored") {
        let mut side = write.clone();
        side.assign("direction", v.field("direction"));
        side.put("swapSides", F::Bool(v.at("swapSides") != &F::Bool(false)));
        request.put("mirrored", winners::mirror(&side)?.at("changes").clone());
    }
    let arg = Action::Argument.read(&request)?;
    if arg.string("status") == Some("omit") {
        return Some(step(arg));
    }

    // Roles form a record on the host. The constant matcher only needs
    // to distinguish that record from a primitive or an explicit nil.
    if arg.has("roles") {
        request.put("value", F::object([]));
    } else if yes(&arg, "always") {
        request.put("value", F::Bool(true));
    } else {
        let value = v.at("args").field(arg.string("field")?)?.field("value");
        request.assign("value", value);
        if value == Some(&F::Null) {
            request.put("reads", F::Bool(reads_nil(&write)));
        }
    }
    let mut decision = Action::Decision.read(&request)?;
    if decision.string("status") != Some("convert") {
        decision.assign("property", write.field("property"));
        return Some(step(decision));
    }
    let mut plan = F::object([
        ("selection", selection),
        ("argument", arg),
        (
            "checkKey",
            F::Bool(yes(&write, "partial") && !write.has("unresolved")),
        ),
        ("write", write),
    ]);
    if component {
        plan.put("component", F::numeric(index));
    }
    plan.assign("observation", decision.field("observation"));
    Some(plan)
}

// An unlisted value may simply not apply to a partial write. A listed
// value with the wrong unit must still reject the declaration.
pub(super) fn missed(v: &F) -> Option<F> {
    let selection = v.at("selection");
    let rule = catalog::lookup(selection.string("input")?)?;
    let write = catalog::selected(rule, selection)?;
    let listed = v
        .string("key")
        .is_some_and(|key| write.at("values").has(key));
    let mut request = F::object([
        ("inert", F::Bool(yes(v, "inert"))),
        ("partial", F::Bool(yes(&write, "partial"))),
        ("listed", F::Bool(listed)),
    ]);
    request.assign("unresolved", write.field("unresolved"));
    let mut result = Action::Converted.read(&request)?;
    result.put("effective", F::Bool(true));
    if result.has("missing") {
        result.assign("property", write.field("property"));
    }
    Some(result)
}

// Winner indices refer only to concrete conversions. Reject a conflicting
// tie even if a stronger write supersedes both. Only winners consume siblings.
pub(super) fn finish(v: &F) -> Option<F> {
    let rule = catalog::lookup(v.string("input")?)?;
    let F::List(steps) = v.field("steps")? else {
        return None;
    };
    let mut writes = vec![];
    let mut actions = vec![];
    for step in steps {
        if step.has("value") {
            writes.push(step);
            let mut action = F::object([
                ("effective", F::Bool(true)),
                ("property", step.field("property")?.clone()),
            ]);
            action.assign("precedence", step.field("precedence"));
            action.assign("default", step.field("default"));
            actions.push(action);
        } else {
            actions.push(step.clone());
        }
    }
    let mut request = F::object([
        ("steps", F::List(actions)),
        ("empty", F::Bool(rule.writes.as_ref()?.is_empty())),
        ("args", v.at("args").clone()),
    ]);
    request.assign("noEffect", rule.rest.get("noEffect"));
    let plan = Action::Compound.read(&request)?;
    let write = |index: &F| writes.get(number(index)? as usize).copied();
    for tie in plan.at("ties").items() {
        let [first, next] = tie.items() else {
            return None;
        };
        if write(first)?.field("value")? != write(next)?.field("value")? {
            return None;
        }
    }
    let mut kept = vec![];
    for item in plan.at("kept").items() {
        let index = item.field("index")?;
        let winner = write(index)?;
        let mut row = F::object([("index", index.clone())]);
        row.assign("component", winner.field("component"));
        kept.push(row);
    }
    Some(F::object([
        ("kept", F::List(kept)),
        ("missing", plan.at("missing").clone()),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn fact(value: Value) -> F {
        serde_json::from_value(value).expect("test observations")
    }

    #[test]
    fn a_known_axis_selects_a_write_but_an_unknown_axis_cannot_supply_a_value() {
        let input =
            "Compose/androidx.compose.material3.NonInteractiveScrollbar.crossAxisTrackInset";
        let observe = |axis: &str| {
            bind(&fact(json!({
                "input": input, "index": 0, "args":{"":{"value":9}},
                "sibling":{"key":axis,"exact":axis,"plain":true}
            })))
        };
        for (axis, property) in [("Vertical", "marginStart"), ("Horizontal", "marginTop")] {
            let plan = observe(axis).expect("selected axis");
            assert_eq!(plan.at("write").string("property"), Some(property));
            assert_eq!(plan.at("selection").string("choice"), Some(axis));
        }
        assert!(observe("Diagonal").is_none());
    }

    #[test]
    fn partial_writes_distinguish_an_unlisted_value_from_a_bad_unit() {
        let selection = json!({"input":"Android/R.attr.backgroundDimEnabled","index":0});
        let result = |key: &str| missed(&fact(json!({"selection":selection,"key":key})));
        assert_eq!(
            result("true").expect("not applicable").string("status"),
            Some("omit")
        );
        assert!(result("false").is_none());
        let no_effect = |value: bool| {
            finish(&fact(json!({"input":"Android/R.attr.backgroundDimEnabled",
                "args":{"":{"value":value}},"steps":[{"status":"omit","effective":true}]})))
        };
        assert!(no_effect(true).is_some());
        assert!(no_effect(false).is_none());
    }

    #[test]
    fn a_weaker_conflicting_tie_invalidates_the_group_before_consuming_a_sibling() {
        let result = |value: i32| {
            finish(&fact(json!({
                "input":"Android/R.attr.backgroundDimEnabled",
                "steps":[
                    {"status":"omit"},
                    {"property":"display","value":{"number":1},"component":0},
                    {"property":"display","value":{"number":value},"component":1},
                    {"property":"display","value":{"number":3},"precedence":2,"component":2}
                ]
            })))
        };
        assert!(result(2).is_none());
        let plan = result(1).expect("identical tie");
        let [winner] = plan.at("kept").items() else {
            panic!("one winner")
        };
        assert_eq!(winner.at("index").number(), Some(2.));
        assert_eq!(winner.at("component").number(), Some(2.));
    }

    #[test]
    fn a_physical_margin_with_no_direction_requires_a_matching_sibling() {
        let mut request = json!({"input":"Android/R.attr.layout_marginLeft","index":0,
            "args":{"":{"value":4}}});
        assert!(bind(&fact(request.clone())).is_none());
        request["equalInput"] = json!(true);
        assert!(bind(&fact(request.clone())).is_some());
        request["equalInput"] = json!(false);
        request["direction"] = json!("rtl");
        assert!(bind(&fact(request)).is_some());
    }
}
