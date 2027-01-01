//! The step plan supplies the visible body and button facts. Preserve all
//! builder results by reference, including uncalled and empty builders.
use super::prepared::{many, place};
use super::*;
pub(super) fn apply(found: Js, value: Js, context: Js) -> Outcome {
    let given = context.field("given");
    let icons = if absent(given.field("stepIconBuilder")) {
        array()
    } else {
        readers::callbacks::returned(given.field("stepIconBuilder"))
    };
    let custom = !absent(given.field("controlsBuilder"));
    let controls = if custom {
        readers::callbacks::returned(given.field("controlsBuilder"))
    } else {
        boolean(false)
    };
    let steps = if is_array(value) {
        mapped(value, |i, step| {
            let args = step.field("arguments");
            Ok(object([
                ("type", step.field("type")),
                ("active", args.field("isActive")),
                ("label", boolean(!absent(args.field("label")))),
                ("icon", boolean(!absent(get(icons, numeric(f64::from(i)))))),
            ]))
        })?
    } else {
        boolean(false)
    };
    let observed = object([
        ("open", fallback(given.field("currentStep"), || numeric(0.))),
        ("type", given.field("type")),
        ("custom", boolean(custom)),
        ("continue", boolean(!absent(given.field("onStepContinue")))),
        ("cancel", boolean(!absent(given.field("onStepCancel")))),
        ("steps", steps),
    ]);
    let plan = actions::prepared_value(text("steps"), observed)?;
    if !truth(plan) {
        return Ok(boolean(false));
    }
    for (name, answer) in [("stepIconBuilder", icons), ("controlsBuilder", controls)] {
        if answer == NONE {
            append(found.field("unresolved"), text(name));
            append(found.field("uncalled"), text(name))
        }
    }
    let buttons = if custom {
        object([("controls", many(controls))])
    } else {
        let speaker = context.field("speaker");
        let label = |name: &str| -> Outcome {
            let word = actions::said(speaker, text(name))?;
            Ok(list(&[word]))
        };
        object([
            ("continue", label("material.continueButtonLabel")?),
            ("cancel", label("material.cancelButtonLabel")?),
        ])
    };
    let rows = mapped(plan.field("places"), |i, entry| {
        let step = at(value, i);
        let args = fallback(step.field("arguments"), fresh);
        let header = builtins::without(args, list(&[text("content")]))?;
        let number = entry.field("number");
        let slots = if number == NONE {
            object([("own-icon", list(&[at(icons, i)]))])
        } else {
            object([("number", list(&[number]))])
        };
        let numbers = entry.field("numbers");
        let args = if numbers.yes("open") {
            assign(numbers, plan.field("buttons"));
            assign(slots, buttons);
            spread(object([("content", args.field("content"))]), header)
        } else {
            header
        };
        set(
            args,
            text("place"),
            object([("numbers", numbers), ("slots", slots)]),
        );
        Ok(write(step, "arguments", args))
    })?;
    place(
        found,
        object([
            ("numbers", plan.field("numbers")),
            ("slots", object([("content", rows)])),
        ]),
    )?;
    let body = plan.field("body");
    if body == NONE {
        return Ok(NONE);
    }
    let content = get(value, body).field("arguments").field("content");
    let slots = if absent(content) {
        buttons
    } else {
        spread(object([("body", many(content))]), buttons)
    };
    place(
        found,
        object([
            ("numbers", fallback(plan.field("buttons"), fresh)),
            ("slots", slots),
        ]),
    )
}
