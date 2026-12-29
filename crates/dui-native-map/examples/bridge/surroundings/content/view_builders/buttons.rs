//! The inset face is painted below the state highlight and label.
use super::*;
use facts::call;
pub(super) fn when<const N: usize>(conditions: [&str; N], style: Js) -> Js {
    rule(list(&conditions.map(text)), style)
}
pub(super) fn background(color: Js) -> Js {
    object([("background", color)])
}
pub(super) fn centered() -> Outcome {
    views::apply("view-centred", NONE, NONE, NONE)
}
pub(super) fn slot(name: &str, style: Js) -> Outcome {
    views::apply("view-text", text(name), NONE, style)
}
fn button(root: Js) -> Outcome {
    views::apply("view-look", root, NONE, NONE)
}
struct Button {
    facts: Js,
    inset: Js,
    id: &'static str,
}
impl Button {
    fn read(&self, key: &str, id: &str) -> Outcome {
        call(self.facts, key, &[text(id)])
    }
    fn paint(&self, id: &str, place: &str, color: &str) -> Outcome {
        call(self.facts, "paint", &[text(id), text(place), text(color)])
    }
    fn color(&self, id: &str, token: &str) -> Outcome {
        call(self.facts, "textColor", &[text(id), text(token)])
    }
    fn bounds(&self) -> Js {
        let x = self.inset.field("x");
        let y = self.inset.field("y");
        object([
            ("position", text("absolute")),
            ("left", x),
            ("right", x),
            ("top", y),
            ("bottom", y),
        ])
    }
    fn face(&self, more: Js) -> Outcome {
        let disabled = format!("{}-disabled", self.id);
        let style = self.bounds();
        put(style, "borderRadius", self.read("corner", &disabled)?);
        put(style, "background", self.paint(self.id, "fill", "$button")?);
        put(style, "elevation", self.read("elevation", self.id)?);
        let states = list(&[
            when(
                ["pressed"],
                object([(
                    "elevation",
                    self.read("elevation", &format!("{}-pressed", self.id))?,
                )]),
            ),
            when(
                ["disabled"],
                object([
                    ("elevation", self.read("elevation", &disabled)?),
                    (
                        "background",
                        self.paint(&disabled, "fill", "$buttonDisabled")?,
                    ),
                ]),
            ),
        ]);
        for item in entries(more) {
            append(states, item)
        }
        Ok(object([
            ("name", text("face")),
            ("style", style),
            ("when", states),
        ]))
    }
    fn highlight(&self) -> Outcome {
        let states = views::apply("view-states", NONE, NONE, NONE)?;
        for state in states.fields() {
            self.paint(
                &format!("{}-{}", self.id, string_value(state)),
                "fill",
                &format!("{} over $button", string_value(get(states, state))),
            )?;
        }
        let style = self.bounds();
        put(
            style,
            "borderRadius",
            self.read("corner", &format!("{}-disabled", self.id))?,
        );
        Ok(object([
            ("name", text("highlight")),
            ("style", style),
            ("when", views::apply("view-highlights", NONE, NONE, NONE)?),
        ]))
    }
    fn box_style(&self) -> Outcome {
        let frame = self.read("size", "button")?;
        let label = self.read("label", "button")?.field("frame");
        Ok(spread(
            centered()?,
            object([
                ("minHeight", frame.field("height")),
                ("minWidth", frame.field("width")),
                ("paddingX", label.field("x")),
            ]),
        ))
    }
    fn bare(&self, variant: &str, id: &str) -> Outcome {
        Ok(when(
            [&format!("variant:{variant}")],
            object([
                ("background", self.paint(id, "fill", "#00000000")?),
                ("elevation", self.read("elevation", id)?),
            ]),
        ))
    }
    fn label(&self) -> Outcome {
        let view = |n| {
            call(
                self.facts,
                "view",
                &[text("alert-dialog"), text("Button"), numeric(n)],
            )
        };
        let bar = view(0.)?;
        let narrow = view(1.)?;
        let label = call(self.facts, "label", &[text("alert-dialog"), numeric(2.)])?.field("frame");
        let small = self
            .read("label", "button-small")?
            .field("frame")
            .field("x");
        let style = self.box_style()?;
        put(style, "gap", numeric(8.));
        put(style, "color", self.color("button", "$textPrimary")?);
        let states = list(&[
            when(
                ["variant:button-bar"],
                object([
                    ("minWidth", narrow.field("width")),
                    ("minHeight", bar.field("height")),
                    (
                        "paddingX",
                        numeric(as_number(label.field("x")) - as_number(bar.field("x"))),
                    ),
                ]),
            ),
            when(
                ["size:small"],
                object([("minWidth", numeric(48.)), ("paddingX", small)]),
            ),
        ]);
        for (variant, id, active, disabled) in [
            (
                "variant:colored",
                "button.colored",
                "$inverse",
                "$inverseFaint",
            ),
            (
                "variant:borderless-colored|button-bar",
                "button.borderless-colored",
                "$accent",
                "$controlDisabled",
            ),
        ] {
            append(
                states,
                when([variant], object([("color", self.color(id, active)?)])),
            );
            append(
                states,
                when(
                    [variant, "disabled"],
                    object([("color", self.color(&format!("{id}-disabled"), disabled)?)]),
                ),
            );
        }
        let more = list(&[
            when(
                ["variant:colored", "!disabled"],
                object([
                    (
                        "background",
                        self.paint("button.colored", "fill", "$accent")?,
                    ),
                    ("elevationAmbientColor", text("$accent")),
                    ("elevationSpotColor", text("$accent")),
                ]),
            ),
            self.bare("borderless", "button.borderless")?,
            self.bare("borderless-colored", "button.borderless-colored")?,
            self.bare("button-bar", "button.borderless-colored")?,
        ]);
        let align = || object([("textAlign", text("center"))]);
        let parts = list(&[
            self.face(more)?,
            self.highlight()?,
            object([
                ("name", text("icon")),
                ("style", object([("square", numeric(24.))])),
                ("slot", text("icon")),
            ]),
            slot("label", align())?,
            slot("content", align())?,
        ]);
        button(object([
            ("name", text("button")),
            ("type", text("button")),
            ("style", style),
            ("when", states),
            ("parts", parts),
        ]))
    }
    fn icon(&self) -> Outcome {
        let size = self.read("size", self.id)?;
        let pad = |key| numeric((as_number(size.field(key)) - 24.) / 2.);
        let (x, y) = (pad("width"), pad("height"));
        let flat = "icon-button.borderless";
        let bounds = self.read("size", flat)?;
        let image = call(
            self.facts,
            "drawable",
            &[text(flat), text("ImageButton"), text("image")],
        )?;
        let style = spread(
            centered()?,
            object([
                ("padding", list(&[y, x, y, x])),
                ("color", text("$textPrimary")),
            ]),
        );
        let states = list(&[when(
            ["variant:borderless"],
            object([
                ("padding", numeric(0.)),
                ("minWidth", bounds.field("width")),
                ("height", bounds.field("height")),
            ]),
        )]);
        let square = |n| object([("square", n)]);
        let parts = list(&[
            self.face(list(&[self.bare("borderless", flat)?]))?,
            self.highlight()?,
            object([
                ("name", text("icon")),
                ("style", square(numeric(24.))),
                (
                    "when",
                    list(&[when(["variant:borderless"], square(image.field("width")))]),
                ),
                ("slot", text("icon")),
            ]),
            slot("content", NONE)?,
        ]);
        button(object([
            ("name", text("button")),
            ("style", style),
            ("when", states),
            ("parts", parts),
        ]))
    }
    fn toggle(&self) -> Outcome {
        let line = call(
            self.facts,
            "run",
            &[text(self.id), text("column"), text("$control")],
        )?;
        let bottom = as_number(self.read("size", self.id)?.field("height"))
            - as_number(line.field("start"))
            - as_number(line.field("length"));
        let style = self.box_style()?;
        put(style, "color", self.color(self.id, "$textPrimary")?);
        let face = self.face(array())?;
        let highlight = self.highlight()?;
        let x = self.inset.field("x");
        let stripe = object([
            ("position", text("absolute")),
            ("left", x),
            ("right", x),
            ("bottom", numeric(bottom)),
            ("height", line.field("length")),
            ("background", self.paint(self.id, "line", "$control")?),
        ]);
        let states = list(&[
            when(
                ["checked"],
                background(self.paint("toggle-button-checked", "line", "$accent")?),
            ),
            when(["disabled"], background(text("$controlDisabled"))),
        ]);
        let label = slot("label", NONE)?;
        put(label, "only", list(&[text("slot:label")]));
        let state = |name, condition, words| {
            object([
                ("name", text(name)),
                (
                    "only",
                    list(&[text(condition), text("!slot:label|content")]),
                ),
                ("text", text(words)),
            ])
        };
        let parts = list(&[
            face,
            highlight,
            object([("name", text("line")), ("style", stripe), ("when", states)]),
            label,
            slot("content", NONE)?,
            state("on", "checked", "ON"),
            state("off", "!checked", "OFF"),
        ]);
        button(object([
            ("name", text("button")),
            ("type", text("button")),
            ("style", style),
            ("parts", parts),
        ]))
    }
}
pub(super) fn apply(id: &'static str, facts: Js, inset: Js) -> Outcome {
    let item = Button { facts, inset, id };
    match id {
        "button" => item.label(),
        "icon-button" => item.icon(),
        "toggle-button" => item.toggle(),
        _ => unreachable!(),
    }
}
