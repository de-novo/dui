//! The date picker as a field for a date with its stepper, and the parts of a date in it.
use super::*;

/// Where the host saw the field of one case: the middle of its outline on each side, and what
/// stays free under the words, which AppKit does not center.
struct FieldBox {
    top: f64,
    right: f64,
    bottom: f64,
    words: f64,
}
/// The foot of the words: a line of text keeps a whole point under its baseline.
fn foot(f: &Facts, id: &str) -> Read<f64> {
    let digits = place(&f.probe(id, "digits")?)?;
    let descender = cell(f, id)?.at("font").n("descender")?;
    Ok(digits.y + digits.height + nearest(-descender))
}
fn field_box(f: &Facts, id: &str) -> Read<FieldBox> {
    let outline = f.probe(id, "outline")?;
    let (inset, line) = (outline.n("inset")?, outline.n("width")?);
    let inside = place(&f.probe(id, "inside")?)?;
    let height = f.frame(id)?.height;
    // The outline is a point wide. Beside a stepper it lies inside the box, and its outer half,
    // which the picture shows apart, counts as the inset.
    let own = line < 1.;
    Ok(FieldBox {
        top: inset + if own { 0. } else { 1. },
        right: round(inside.x + inside.width + if own { 1.75 } else { 0.75 }),
        bottom: height + if own { 1. } else { 0. },
        words: foot(f, id)?,
    })
}

/// The spaces of a mark take their room too.
fn line() -> F {
    obj! { whiteSpace: "pre" }
}
const FIELD: &str = "variant:field";
const BESIDE: &str = "!variant:field";
const LESS: &str = "has:bordered|borderless";
/// SwiftUI, which gives the picker its label, places it by its alignment rect.
const LABELLED: &str = "slot:label";

fn beside(size: &str) -> String {
    id("date-picker", size, &[])
}
fn alone(size: &str) -> String {
    id("date-picker.field", size, &[])
}
fn disabled() -> F {
    rule(["disabled"], obj! { color: "$disabledControlText" })
}

/// Rules that take the alignment insets of each size off a style made of them.
fn aligned(f: &Facts, style: impl Fn(&str, &F) -> Read<F>) -> Read<Vec<F>> {
    let own = sized(|size| {
        let insets = f
            .of(&beside(size))?
            .at("geometry")
            .at("alignmentRectInsets");
        style(size, insets)
    })?;
    let mut rules = vec![rule([LABELLED], own.regular.clone())];
    rules.extend(own.under(&[LABELLED]));
    Ok(rules)
}

/// The room of a field beside its stepper.
fn field_beside(f: &Facts, size: &str) -> Read<F> {
    let id = &beside(size);
    let own = field_box(f, id)?;
    let stepper = place(&f.probe(id, "stepper")?)?;
    Ok(obj! {
        marginStart: 0, marginTop: own.top, marginEnd: round(stepper.x - own.right), height: round(own.bottom - own.top),
        paddingBottom: round(own.bottom - 1. - own.words), fontSize: font_size(f, id)?,
    })
}
/// The same with a plain line, or none, where the words stand a point higher.
fn lined_beside(f: &Facts, size: &str) -> Read<F> {
    let id = &format!("date-picker-bordered-{size}");
    let inset = f.probe(id, "outline")?.n("inset")?;
    let inside = place(&f.probe(id, "inside")?)?;
    // The line reaches into the place where the picture is read for the stepper.
    let stepper = place(&f.probe(&format!("date-picker-borderless-{size}"), "stepper")?)?;
    let height = f.frame(id)?.height;
    Ok(obj! {
        marginTop: inset, marginEnd: round(stepper.x - inside.x - inside.width - 1.), height: height - inset,
        paddingBottom: round(height - 1. - foot(f, id)?),
    })
}
/// The width that the picker asks for lets its last number reach into the end of the field, or
/// keeps some room after it.
fn after(f: &Facts, field: impl Fn(&Facts, &str) -> Read<F>) -> Read<Sized> {
    sized(|size| {
        let id = &beside(size);
        let last = place(f.parts(id)?.at("labels").last()?.at("frame"))?;
        let stepper = f.frame(id)?.width - place(&f.probe(id, "stepper")?)?.x;
        let end = field(f, size)?.n("marginEnd")?;
        let start = cell_width(f, id)? - last.x - last.width - 1. - end - stepper;
        Ok(obj! { marginStart: round(start) })
    })
}
fn corner(f: &Facts, id: &str) -> Read<f64> {
    Ok(number(f, id, "edgeStart", "light")? + 3.)
}

/// The field of the picker. The two styles differ in the outline: with a stepper it lies on the
/// edge of the field, without one around it.
fn field(f: &Facts, near_stepper: &Sized, by_itself: &Sized) -> Read<F> {
    let (regular, regular_alone) = (&beside("regular"), &alone("regular"));
    let outline = f.color_by("dateOutline", regular, "outline", "inside")?;
    let alone_outline = f.color_of("dateFieldOutline", regular_alone, "outline")?;
    let lined = sized(|size| lined_beside(f, size))?;
    let (end, lined_end) = (after(f, field_beside)?, after(f, lined_beside)?);
    let bordered = f.color_of("dateLine", "date-picker.field-bordered-regular", "outline")?;
    let clear = "#00000000";
    let when = arr![
        Each(near_stepper.entries.clone()),
        Each(aligned(f, |size, insets| {
            let top = field_box(f, &beside(size))?.top - insets.n("top")?;
            Ok(obj! { marginTop: round(top) })
        })?),
        rule(
            [FIELD],
            obj! {
                marginTop: 0, marginStart: 0, marginEnd: 0, border: 0, boxShadow: format!("0px 0px 0px 1px {alone_outline}"),
                borderRadius: corner(f, regular_alone)?, paddingStart: 2.5, paddingEnd: 2.5, _: &by_itself.regular,
            },
        ),
        Each(by_itself.under(&[FIELD])),
        rule(
            [LESS],
            obj! { borderRadius: 0, background: clear, borderColor: clear, boxShadow: "none" }
        ),
        rule([LESS, BESIDE], lined.regular.clone()),
        Each(lined.under(&[LESS, BESIDE])),
        rule(["has:bordered"], obj! { borderColor: &bordered }),
        rule(
            ["has:bordered", FIELD],
            obj! { boxShadow: format!("inset 0px 0px 0px 1px {bordered}") }
        ),
        disabled(),
    ];
    let end_when = arr![
        Each(end.entries),
        rule([LESS], lined_end.regular.clone()),
        Each(lined_end.under(&[LESS])),
    ];
    Ok(obj! {
        name: "field",
        source: "measured",
        style: obj! {
            alignItems: "end", grow: 1, shrink: 1, minWidth: 0, color: "$controlText",
            background: f.color_of("dateField", regular, "inside")?, border: 1, borderColor: outline,
            borderRadius: corner(f, regular)?, paddingStart: 1.5, _: &near_stepper.regular,
        },
        when: when,
        parts: [
            obj! { name: "text", style: obj! { _: line(), shrink: 0 }, repeat: "slot:text", slot: "item" },
            obj! {
                name: "end", source: "measured", only: [BESIDE, "slot:text"], style: obj! { width: 0, shrink: 0, _: end.regular },
                when: end_when,
            },
        ],
    })
}

/// The field with its label and its stepper.
pub(super) fn date_picker(f: &Facts) -> Read<F> {
    let near_stepper = sized(|size| field_beside(f, size))?;
    let by_itself = sized(|size| {
        let id = &alone(size);
        let height = f.frame(id)?.height;
        let below = round(height - field_box(f, id)?.words);
        Ok(obj! { height: height, paddingBottom: below, fontSize: font_size(f, id)? })
    })?;
    let height =
        |id: fn(&str) -> String| sized(move |size| Ok(obj! { height: f.frame(&id(size))?.height }));
    let (whole, field_only) = (height(beside)?, height(alone)?);
    let when = arr![
        Each(whole.entries),
        Each(aligned(f, |size, insets| {
            let height = f.frame(&beside(size))?.height - insets.n("top")? - insets.n("bottom")?;
            Ok(obj! { height: height })
        })?),
        rule([FIELD], field_only.regular.clone()),
        Each(field_only.under(&[FIELD])),
        disabled(),
    ];
    // SwiftUI sets the label before the field, centered on it.
    let label = obj! { alignSelf: "center", whiteSpace: "nowrap", textWidthRounding: "whole", marginEnd: 8 };
    Ok(obj! {
        source: "datePicker",
        hands: ["size", "number:equal-digits"],
        plain: plain(near_stepper.entries.iter().chain(&by_itself.entries)),
        open: [
            obj! { if: [LESS, LABELLED], what: "A field without its bezel beside a label of SwiftUI" },
            obj! { if: ["!slot:text"], what: "The date to show is not known" },
            obj! { if: ["variant:compact"], what: "The compact style, which the host has not measured" },
            drawn("The arrow"),
        ],
        root: obj! {
            name: "picker",
            style: obj! { alignItems: "start", _: whole.regular, color: "$label" },
            when: when,
            parts: [
                obj! { name: "label", only: [LABELLED], style: label, slot: "label" },
                field(f, &near_stepper, &by_itself)?,
                stepper(f)?,
            ],
        },
    })
}

/// The stepper of a date field, which has its own sizes.
fn stepper(f: &Facts) -> Read<F> {
    let probe = |size: &str| place(&f.probe(&beside(size), "stepper")?);
    let own = sized(|size| {
        let id = &beside(size);
        let own = probe(size)?;
        Ok(obj! {
            marginTop: own.y, marginEnd: round(f.frame(id)?.width - own.x - own.width), width: own.width, height: own.height,
            borderRadius: radius_of(&f.probe(id, "stepper")?)?,
        })
    })?;
    let middle = sized(|size| {
        let (own, line) = (probe(size)?, place(&f.probe(&beside(size), "middle")?)?);
        Ok(
            obj! { left: round(line.x - own.x), top: round(line.y - own.y), width: line.width, height: line.height },
        )
    })?;
    let color = |token: &str, name: &str| {
        let pale = id("date-picker", "regular", &["disabled"]);
        Ok::<_, String>([
            f.color_of(token, &beside("regular"), name)?,
            f.color_of(&format!("{token}Disabled"), &pale, name)?,
        ])
    };
    let [fill, pale_fill] = color("dateStepper", "stepper")?;
    let [line, pale_line] = color("dateStepperLine", "middle")?;
    let [arrow, pale_arrow] = color("dateArrow", "upArrow")?;
    let middle = obj! {
        name: "middle",
        style: obj! { position: "absolute", background: line, _: middle.regular },
        when: arr![Each(middle.entries), rule(["disabled"], obj! { background: pale_line })],
    };
    let chevron = |name: &str, direction: &str| {
        let part = Part {
            name: &format!("date-{name}"),
            id: &beside,
            probe: name,
            at_end: false,
            style: obj! { color: &arrow },
            when: vec![rule(["disabled"], obj! { color: &pale_arrow })],
        };
        let draw = |m: &F, _: &str| mark(m, "chevron", direction);
        marked(
            f,
            Mark {
                part,
                draw: &draw,
                origin: Some(&probe),
                conditions: &[],
            },
        )
    };
    let when = arr![
        Each(own.entries),
        Each(aligned(f, |size, insets| {
            let own = probe(size)?;
            let end = f.frame(&beside(size))?.width - own.x - own.width - insets.n("right")?;
            Ok(obj! { marginTop: round(own.y - insets.n("top")?), marginEnd: round(end) })
        })?),
        rule(["disabled"], obj! { background: pale_fill }),
    ];
    Ok(obj! {
        name: "stepper",
        source: "measured",
        only: [BESIDE],
        style: obj! { position: "relative", background: fill, _: own.regular },
        when: when,
        parts: arr![middle, Each(chevron("upArrow", "up")?), Each(chevron("downArrow", "down")?)],
    })
}

/// SwiftUI asks for digits of one width, so every room is as wide as its digits.
const EQUAL: &str = "has:equal-digits";
const DIGITS: [(&str, f64); 7] = [
    ("month", 2.),
    ("day", 2.),
    ("year", 4.),
    ("hour", 2.),
    ("hour-24", 2.),
    ("minute", 2.),
    ("second", 2.),
];
/// Which case shows each part of a date in the sizes of the control, and where in the line.
const PIECES: [(&str, &str, usize); 8] = [
    ("month", "date-picker", 0),
    ("day", "date-picker", 2),
    ("year", "date-picker", 4),
    ("hour", "date-picker-seconds", 0),
    ("minute", "date-picker-seconds", 2),
    ("second", "date-picker-seconds", 4),
    ("period", "date-picker-seconds", 6),
    ("hour-24", "date-picker-german-both", 6),
];

/// One part of a date: a number at the end of a room for the widest one it may be, or the mark
/// between two of them, as wide as it is.
pub(super) fn date_field(f: &Facts) -> Read<F> {
    let label_width = |id: &str, at: usize| {
        let labels = f.parts(id)?.at("labels");
        let label = labels.nth(at).map_err(|error| format!("{id}: {error}"))?;
        label.at("frame").n("width")
    };
    // The line is that of the system font, also for a word in a script the font does not have.
    let fonts = sized(|size| {
        let font = cell(f, &beside(size))?.at("font");
        let height = nearest(font.n("ascender")?) + nearest(-font.n("descender")?);
        Ok(obj! { fontSize: font.n("pointSize")?, lineHeight: height })
    })?;
    let mut when = fonts.entries.clone();
    let mut entries = fonts.entries;
    for (name, kind, at) in PIECES {
        let room =
            sized(|size| Ok(obj! { minWidth: round(label_width(&id(kind, size, &[]), at)?) }))?;
        let variant: &str = &format!("variant:{name}");
        when.push(rule([variant], room.regular.clone()));
        when.extend(room.under(&[variant]));
        entries.extend(room.entries);
    }
    let feature = |tag: &str| {
        let settings = [obj! { tag: tag, value: 1 }];
        obj! { fontFeatures: obj! { kind: "fontFeatures", settings: settings } }
    };
    when.push(rule([EQUAL], feature("tnum")));
    // Between two numbers the font raises a colon, as beside capitals.
    when.push(rule(["variant:time-mark"], feature("case")));
    let digit = label_width("date-picker-swiftui", 5)? / 4.;
    for (name, digits) in DIGITS {
        let width = round(digits * digit);
        when.push(rule(
            arr![EQUAL, format!("variant:{name}")],
            obj! { minWidth: width },
        ));
    }
    let open = ["mini", "small", "large", "extra-large"].map(|size| {
        obj! { if: arr![EQUAL, format!("size:{size}")], what: "The width of the numbers of SwiftUI in the other sizes" }
    });
    Ok(obj! {
        source: "datePicker",
        open: open,
        // A mark is as wide as it is.
        plain: arr![Each(plain(&entries)), "mark"],
        root: obj! {
            name: "field",
            source: "measured",
            style: obj! { _: line(), justifyContent: "end", _: fonts.regular },
            when: when,
            parts: [obj! { name: "content", style: line(), slot: "content" }],
        },
    })
}
