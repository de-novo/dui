//! What the pickers of the library share: texts, pictures and buttons at the places the host has
//! them in the window of the dialog.
use super::*;

const STATES: [&str; 3] = ["hovered", "pressed", "focused"];
/// The colors of a part under a pointer, under a finger and with the focus.
pub(in super::super) type Inks = [String; 3];
/// The three highlights of a button in `ink`; a finger may have a color of its own.
pub(in super::super) fn inks(ink: &str, shares: [f64; 3], finger: &str) -> Inks {
    let [hovered, pressed, focused] = shares.map(shown);
    [
        format!("{ink}/{hovered}"),
        format!("{finger}/{pressed}"),
        format!("{ink}/{focused}"),
    ]
}
/// The rules of a part that is touched, whose ground is `under` where it has one. `only` comes
/// before their own conditions.
pub(super) fn touches(part: &str, colors: &Inks, under: Option<&str>, only: Option<&str>) -> Js {
    let out = array();
    for (state, color) in STATES.iter().zip(colors) {
        let color = match under {
            Some(under) => format!("{color} over {under}"),
            None => color.clone(),
        };
        let conditions = array();
        if let Some(only) = only {
            append(conditions, text(only))
        }
        append(conditions, text(&format!("has:touched-{part}")));
        append(conditions, text(state));
        append(out, rule(conditions, js!({ background: color })))
    }
    out
}

/// The side of the window that a place is measured from.
#[derive(Clone, Copy)]
pub(super) enum Edge {
    Left,
    Right,
}
/// A box in the window.
#[derive(Clone, Copy)]
pub(super) struct Frame {
    pub(super) x: Js,
    pub(super) y: Js,
    pub(super) width: Js,
    pub(super) height: Js,
}
impl Frame {
    pub(super) fn of(frame: Js) -> Self {
        Self {
            x: frame.need("x"),
            y: frame.need("y"),
            width: frame.need("width"),
            height: frame.need("height"),
        }
    }
}

/// The measured case of a picker, asked for its texts by their words.
pub(super) struct Window {
    pub(super) facts: Facts,
    pub(super) id: String,
    pub(super) frame: Js,
}
impl Window {
    pub(super) fn new(facts: Facts, id: &str) -> Result<Self, Js> {
        Ok(Self {
            facts,
            id: id.to_owned(),
            frame: facts.size(id)?,
        })
    }
    pub(super) fn view(&self, name: &str, index: u32) -> Outcome {
        self.facts.view(&self.id, name, index)
    }
    pub(super) fn nodes(&self) -> Outcome {
        Ok(self.facts.case(&self.id)?.need("parts").need("nodes"))
    }
    pub(super) fn named(&self, id: &str) -> Outcome {
        let view = found(self.nodes()?, |one| equal(one.need("id"), text(id)));
        if !truth(view) {
            return fail(&format!("{} has no view {id}", self.id));
        }
        Ok(view.need("frame"))
    }
    /// The label with these words, and which one of the case it is.
    fn words(&self, words: &str) -> Result<(Js, u32), Js> {
        let labels = self.facts.case(&self.id)?.need("parts").need("labels");
        labels.need("findIndex");
        for index in 0..length(labels) {
            let label = at(labels, index);
            if equal(label.need("text"), text(words)) {
                return Ok((label, index));
            }
        }
        Err(fail(&format!("{} has no text {words}", self.id))?)
    }
    pub(super) fn place(&self, words: &str) -> Outcome {
        Ok(self.words(words)?.0.need("frame"))
    }
    /// Checks a text and its color against what the picture shows.
    pub(super) fn ink(&self, words: &str, color: &str) -> Result<(), Js> {
        self.font(words, color, false).map(|_| ())
    }
    /// The style of a text in a color that the picture shows it in. `upper` is a text in capitals.
    pub(super) fn font(&self, words: &str, color: &str, upper: bool) -> Outcome {
        let (label, index) = self.words(words)?;
        self.facts.ink(&self.id, color, index)?;
        let font = label.need("font");
        let spacing = fallback(font.need("letterSpacing"), || numeric(0.));
        let size = font.need("size");
        let out = js!({
            fontSize: size,
            fontWeight: font.need("weight"),
            letterSpacing: rounded(as_number(size) * as_number(spacing), 100.),
            fontExtentPadding: helper("paddingOf", label, NONE, NONE, NONE)?,
            whiteSpace: "nowrap",
        });
        if upper {
            put(out, "textTransform", text("uppercase"))
        }
        put(out, "color", text(color));
        Ok(out)
    }
    /// A text at its place in the window.
    pub(super) fn text(&self, words: &str, color: &str, part: Js, upper: bool) -> Outcome {
        let frame = self.place(words)?;
        Ok(js!({
            name: "text",
            style: {
                position: "absolute",
                left: frame.need("x"),
                top: frame.need("y"),
                ..self.font(words, color, upper)?,
            },
            ..part,
        }))
    }

    fn from(&self, frame: Frame, edge: Edge) -> (&'static str, Js) {
        match edge {
            Edge::Left => ("left", frame.x),
            Edge::Right => {
                let left = number(self.frame, "width") - as_number(frame.x);
                ("right", numeric(left - as_number(frame.width)))
            }
        }
    }
    /// The highlight of a button without a ground, at its place from the `edge`.
    pub(super) fn highlight(
        &self,
        part: &str,
        frame: Frame,
        colors: &Inks,
        corner: f64,
        edge: Edge,
    ) -> Js {
        let (side, from) = self.from(frame, edge);
        js!({
            name: "highlight",
            only: [format!("has:touched-{part}")],
            style: {
                position: "absolute",
                [side]: from,
                top: frame.y,
                width: frame.width,
                height: frame.height,
                borderRadius: corner,
            },
            when: touches(part, colors, None, None),
        })
    }
    /// Checks what the host shows on a touched part against its rules.
    pub(super) fn touched(&self, part: &str, colors: &Inks, under: &str) -> Result<(), Js> {
        for (state, color) in STATES.iter().zip(colors) {
            let id = format!("{}-{part}-{state}", self.id);
            self.facts
                .paint(&id, "touched", &format!("{color} over {under}"))?;
        }
        Ok(())
    }
    /// A picture in the middle of a button that has no ground, at its place from the `edge`, or
    /// `before` the middle.
    pub(super) fn picture(
        &self,
        name: &str,
        frame: Js,
        glyph: &str,
        color: &str,
        edge: Edge,
        before: f64,
    ) -> Js {
        let frame = Frame::of(frame);
        let (side, from) = self.from(frame, edge);
        let style = js!({ square: 24 });
        if before != 0. {
            put(style, "marginEnd", numeric(2. * before))
        }
        js!({
            name: name,
            style: {
                ..centred(),
                position: "absolute",
                [side]: from,
                top: frame.y,
                width: frame.width,
                height: frame.height,
                color: color,
            },
            parts: [{ name: "i", style: style, glyph: glyph }],
        })
    }
    /// A button with a text at its place from the right side. `ready` says when it can be used, and
    /// `ink` is the color of its text on a ground that the plain button is not made for.
    pub(super) fn action(
        &self,
        name: &str,
        id: &str,
        label: &str,
        ready: Option<&str>,
        ink: Option<&str>,
    ) -> Outcome {
        let frame = Frame::of(self.named(id)?);
        let (side, from) = self.from(frame, Edge::Right);
        let place = js!({
            ..centred(),
            position: "absolute",
            [side]: from,
            top: frame.y,
            width: frame.width,
            height: frame.height,
        });
        if let Some(ink) = ink {
            let resting = format!("!{}", ready.unwrap_or("undefined"));
            let words = js!({
                name: "label",
                type: "labelLarge",
                style: { whiteSpace: "nowrap", color: ink },
                when: [on!([resting], { color: format!("{ink}/0.6") })],
                text: label,
            });
            return Ok(js!([{ name: name, style: place, parts: [words] }]));
        }
        let button = || js!({ kind: "button", variant: "button-bar", texts: { label: label } });
        let used = js!([{ name: "button", use: button() }]);
        let Some(ready) = ready else {
            return Ok(js!([{ name: name, style: place, parts: used }]));
        };
        let disabled = js!({ ..button(), state: ["disabled"] });
        Ok(js!([
            { name: name, only: [ready], style: place, parts: used },
            {
                name: name,
                only: [format!("!{ready}")],
                style: place,
                parts: [{ name: "button", use: disabled }],
            },
        ]))
    }
}

/// The window of a dialog: a surface in `color` with its corners over the page.
pub(super) fn ground(facts: Facts, id: &str, color: &str, corner: Option<f64>) -> Outcome {
    let corner = match corner {
        Some(corner) => numeric(corner),
        None => facts.corner(id)?,
    };
    Ok(js!({
        borderRadius: corner,
        background: facts.paint(id, "fill", color)?,
        color: "$onSurface",
        elevation: facts.elevation(id)?,
    }))
}

/// The parts of one form of a picker.
pub(super) fn formed(only: &[&str], parts: Js) -> Js {
    let out = array();
    for one in entries(parts) {
        let conditions = list(&only.iter().map(|name| text(name)).collect::<Vec<_>>());
        extend_array(conditions, listed(one.need("only")));
        append(out, js!({ ..one, only: conditions }))
    }
    out
}
