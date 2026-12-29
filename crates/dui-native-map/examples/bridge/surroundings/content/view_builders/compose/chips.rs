//! Compose chips supply their own icons. A selected chip does not add a
//! checkmark, and the border is inside the measured padding.
use super::*;
use buttons::when;
struct State {
    variant: &'static str,
    selected: bool,
    disabled: bool,
}
impl State {
    fn style(&self, f: Js, tokens: Js, ink: Option<(&str, &str)>) -> Outcome {
        let id = format!("chip.{}-compose", self.variant);
        let token = |id: &str, field: &str| -> Outcome {
            let pair = answer(f, text(id), |one| {
                Ok(if field == "border" {
                    strict_get(one.field("border"), text("color"))
                } else {
                    strict_get(one.field("colors"), text(field))
                })
            })?;
            facts::call(tokens, "of", &[pair])
        };
        if let Some((key, capital)) = ink {
            let field = if self.disabled {
                format!("disabled{capital}")
            } else if self.selected {
                format!("selected{capital}")
            } else {
                key.to_owned()
            };
            return Ok(object([("color", token(&id, &field)?)]));
        }
        let (suffix, fill) = match (self.selected, self.disabled) {
            (true, true) => ("-selected-disabled", "disabledSelectedContainer"),
            (true, false) => ("-selected", "selectedContainer"),
            (false, true) => ("-disabled", "disabledContainer"),
            (false, false) => ("", "container"),
        };
        let id = format!("{id}{suffix}");
        Ok(object([
            ("background", token(&id, fill)?),
            ("borderColor", token(&id, "border")?),
        ]))
    }
}
fn rules(f: Js, tokens: Js, ink: Option<(&str, &str)>) -> Outcome {
    let out = array();
    for variant in ["filter", "input", "assist", "suggestion"] {
        let selectable = matches!(variant, "filter" | "input");
        for selected in [false, true] {
            if selected && !selectable {
                continue;
            }
            for disabled in [false, true] {
                let conditions = list(&[text(&format!("variant:{variant}"))]);
                if selectable {
                    append(
                        conditions,
                        text(if selected { "selected" } else { "!selected" }),
                    )
                }
                append(
                    conditions,
                    text(if disabled { "disabled" } else { "!disabled" }),
                );
                let state = State {
                    variant,
                    selected,
                    disabled,
                };
                append(out, rule(conditions, state.style(f, tokens, ink)?))
            }
        }
    }
    Ok(out)
}
fn places(f: Js, id: &str, piece: Option<&str>) -> Outcome {
    let parts = f.field("cases").field(&format!("chip.{id}")).field("parts");
    if !truth(parts) {
        return fail(&format!("no measured chip {id}"));
    }
    let label = strict_get(parts.field("labels"), numeric(0.)).field("frame");
    let missing = || fail(&format!("a piece of chip {id} has no frame"));
    if !truth(label) {
        return missing();
    }
    if let Some(key) = piece {
        let frame = strict_get(parts.field("frames"), text(key));
        if !truth(frame) {
            return missing();
        }
        return Ok(frame);
    }
    Ok(label)
}
fn padding(f: Js, id: &str, piece: Option<&str>) -> Outcome {
    Ok(numeric(as_number(places(f, id, piece)?.field("x")) - 1.))
}
fn paddings(f: Js) -> Outcome {
    let input = padding(f, "input-compose", None)?;
    let icon = padding(f, "assist-compose-icons", Some("icon"))?;
    let avatar = padding(f, "input-compose-avatar", Some("avatar"))?;
    Ok(list(&[
        when(
            ["variant:input"],
            object([("paddingStart", input), ("paddingEnd", input)]),
        ),
        when(["slot:icon"], object([("paddingStart", icon)])),
        when(["slot:avatar"], object([("paddingStart", avatar)])),
        when(["slot:trailing-icon"], object([("paddingEnd", icon)])),
    ]))
}
pub(super) fn build(base: Js, f: Js, tokens: Js) -> Outcome {
    let entry = clone_value(base)?;
    put(entry, "source", text("measured"));
    let root = entry.field("root");
    let label = places(f, "assist-compose-icons", None)?;
    let icon = places(f, "assist-compose-icons", Some("icon"))?;
    let gap =
        as_number(label.field("x")) - as_number(icon.field("x")) - as_number(icon.field("width"));
    let style = root.field("style");
    put(style, "paddingX", padding(f, "assist-compose", None)?);
    put(style, "gap", numeric(gap));
    let states = paddings(f)?;
    extend_array(states, rules(f, tokens, Some(("label", "Label")))?);
    extend_array(states, rules(f, tokens, None)?);
    put(root, "when", states);
    let parts = array();
    let original = root.field("parts");
    if !absent(original) {
        for item in entries(original) {
            if !matches!(
                string_value(item.field("name")).as_str(),
                "check" | "remove"
            ) {
                append(parts, item)
            }
        }
    }
    put(root, "parts", parts);
    layers::follow(root)?;
    let middle = buttons::centered()?;
    put(middle, "shrink", numeric(0.));
    let icon = named(root, text("icon"))?;
    put(icon, "only", list(&[text("!slot:avatar")]));
    put(icon, "style", middle);
    put(
        icon,
        "when",
        rules(f, tokens, Some(("leading", "Leading")))?,
    );
    let trailing = named(root, text("trailing-icon"))?;
    put(trailing, "style", middle);
    put(
        trailing,
        "when",
        rules(f, tokens, Some(("trailing", "Trailing")))?,
    );
    let avatar = named(root, text("avatar"))?;
    put(
        avatar,
        "style",
        spread(
            middle,
            object([
                ("borderRadius", numeric(9999.)),
                ("overflow", text("hidden")),
            ]),
        ),
    );
    put(
        avatar,
        "when",
        list(&[when(["disabled"], object([("opacity", numeric(0.38))]))]),
    );
    Ok(entry)
}
