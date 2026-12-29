//! The `compose` look of Jetpack Compose's Material 3: each kind starts from its `material3`
//! entry and adds, after that entry's own rules, the colors Compose's `…Defaults` answer in
//! each state, so that they win. A kind `material3` does not describe is built from the
//! measurements alone. Every other kind comes from `material3` unchanged, and the expanded
//! control names it as not measured for Compose.
use super::writing::*;
use super::*;
mod bars;
mod chips;
mod dates;
mod floats;
mod inputs;
mod layers;
mod navigation;
mod overlays;
mod presses;
mod progress;
mod rows;
mod search;
mod shapes;
mod sliders;
mod time;
mod tokens;
use tokens::Tokens;

type Builder = fn(Look) -> Outcome;
const CONTROLS: [(&str, Builder); 44] = [
    ("slider", sliders::slider),
    ("button", presses::button),
    ("icon-button", rows::icon_button),
    ("chip", chips::build),
    ("checkbox", checkbox),
    ("radio-button", radio_button),
    ("text-field", inputs::text_field),
    ("segment", search::segment),
    ("segmented-control", search::segmented_control),
    ("progress-bar", progress::bar),
    ("progress-ring", progress::ring),
    ("split-button", presses::split_button),
    ("split-button-leading", presses::split_leading),
    ("split-button-trailing", presses::split_trailing),
    ("button-group", presses::button_group),
    ("floating-action-button", floats::button),
    ("floating-action-button-menu", floats::menu),
    ("floating-action-button-menu-item", floats::menu_item),
    ("toolbar", bars::toolbar),
    ("search-field", search::field),
    ("search-view", search::view),
    ("range-slider", sliders::range_slider),
    ("refresh-indicator", progress::refresh),
    ("list-row", rows::list_row),
    ("tab-bar", navigation::tab_bar),
    ("tab-bar-item", navigation::tab_bar_item),
    ("navigation-rail", navigation::rail),
    ("navigation-rail-item", navigation::rail_item),
    ("navigation-bar", bars::navigation_bar),
    ("menu", rows::menu),
    ("menu-group", rows::menu_group),
    ("menu-label", rows::menu_label),
    ("menu-item", rows::menu_item),
    ("menu-separator", rows::menu_separator),
    ("tooltip", overlays::tooltip),
    ("scrim", overlays::scrim),
    ("pane-divider", overlays::pane_divider),
    ("carousel", overlays::carousel),
    ("dialog", overlays::dialog),
    ("date-picker", dates::date_picker),
    ("time-picker", time::picker),
    ("time-input", time::input),
    ("time-scroll", time::scroll),
    ("picker-wheel", time::wheel),
];

/// What the builder of a kind reads.
#[derive(Clone, Copy)]
struct Look<'a> {
    /// The entry of the kind in `material3`.
    entry: Js,
    facts: Js,
    tokens: &'a Tokens,
    /// `material3`, with the text styles of Compose.
    base: Js,
}
/// A text style by its name, what the text changes of it, and where the text stands.
struct Typed {
    kind: Js,
    style: Js,
    frame: Js,
}
impl Look<'_> {
    fn control(self, kind: &str) -> Js {
        self.base.need("controls").need(kind)
    }
    fn case(self, id: &str) -> Js {
        self.facts.need("cases").need(id)
    }
    /// The place of a composable, with the room around it that a finger can touch.
    fn whole(self, id: &str) -> Js {
        self.case(id).need("geometry").need("frame")
    }
    /// The place of a composable without that room.
    fn own(self, id: &str) -> Js {
        self.case(id).need("geometry").need("ownFrame")
    }
    fn own_or_whole(self, id: &str) -> Js {
        let own = self.own(id);
        if own == NONE { self.whole(id) } else { own }
    }
    /// A list of what the host found in a case.
    fn parts(self, id: &str, name: &str) -> Js {
        self.case(id).need("parts").need(name)
    }
    fn labels(self, id: &str) -> Js {
        self.parts(id, "labels")
    }
    fn label(self, id: &str, at: u32) -> Js {
        strict_get(self.labels(id), numeric(f64::from(at)))
    }
    fn frame(self, id: &str, name: &str) -> Outcome {
        let parts = self.facts.need("cases").field(id).field("parts");
        let frame = parts.field("frames").field(name);
        if truth(frame) {
            Ok(frame)
        } else {
            fail(&format!("no measured frame {name} of {id}"))
        }
    }
    /// What Compose answers for a case in the light scheme.
    fn light(self, id: &str) -> Js {
        let scene = self.case(id).need("scenes").need("light");
        scene.need("measured").need("style")
    }
    /// What Compose answers for a case in both schemes, by the keys down to the answer.
    fn answer(self, id: &str, path: &[&str]) -> Outcome {
        let read = |scheme: &str| -> Outcome {
            let case = self.facts.need("cases").need(id);
            let scene = if absent(case) {
                NONE
            } else {
                case.need("scenes").need(scheme)
            };
            let style = scene.field("measured").field("style");
            if !truth(style) {
                return fail(&format!("no measured style of {id} in {scheme}"));
            }
            Ok(path.iter().fold(style, |at, key| at.need(key)))
        };
        Ok(js!({ light: read("light")?, dark: read("dark")? }))
    }
    /// An answer that does not depend on the scheme.
    fn size(self, id: &str, path: &[&str]) -> Outcome {
        Ok(self.answer(id, path)?.need("light"))
    }
    fn paint(self, id: &str, path: &[&str]) -> Outcome {
        self.tokens.of(self.answer(id, path)?, None)
    }
    /// A color that gets a name of its own if Material has none like it.
    fn paint_as(self, id: &str, path: &[&str], name: &str) -> Outcome {
        self.tokens.of(self.answer(id, path)?, Some(name))
    }
    fn color(self, id: &str, name: &str) -> Outcome {
        self.paint(id, &["colors", name])
    }
    fn described(self, id: &str, is: impl Fn(Js) -> bool) -> Outcome {
        let parts = self.facts.need("cases").field(id).field("parts");
        let items = parts.field("described");
        let found = if absent(items) {
            NONE
        } else {
            found(items, is)
        };
        if truth(found) {
            Ok(found)
        } else {
            fail(&format!("{id} describes no such part"))
        }
    }
    /// The part of a case that has a text.
    fn saying(self, id: &str, words: &str) -> Outcome {
        self.described(id, |one| equal(one.need("text"), text(words)))
    }
    /// The first text of a case.
    fn typed(self, id: &str) -> Result<Typed, Js> {
        let label = self.label(id, 0);
        let typed = self.styled(label.need("text"))?;
        Ok(Typed {
            frame: label.field("frame"),
            ..typed
        })
    }
    /// The text style with the size, the line and, if one has it, the weight of a text.
    fn styled(self, input: Js) -> Result<Typed, Js> {
        let styles = self.base.field("text");
        for weight in [true, false] {
            for kind in entries(keys(styles)) {
                let style = get(styles, kind).field("style");
                let same = |name: &str| equal(style.field(name), input.field(name));
                if same("fontSize") && same("lineHeight") && (!weight || same("fontWeight")) {
                    let changes = fresh();
                    for name in ["fontWeight", "letterSpacing"] {
                        if !same(name) {
                            put(changes, name, input.field(name))
                        }
                    }
                    return Ok(Typed {
                        kind,
                        style: changes,
                        frame: NONE,
                    });
                }
            }
        }
        fail(&format!(
            "no text style has {}/{}",
            string_value(input.field("fontSize")),
            string_value(input.field("lineHeight"))
        ))?;
        unreachable!()
    }
}

/// Adds rules or parts to a list. A missing one is refused.
fn push(target: Js, key: &str, items: &[Js]) {
    let out = target.need(key);
    need(out, "push");
    for &one in items {
        append(out, one)
    }
}
fn find(root: Js, name: &str) -> Js {
    if is_named(root, name) {
        return root;
    }
    let mut found = NONE;
    let children = root.field("parts");
    if !absent(children) {
        // Later siblings are read even after a match, so a broken one is refused.
        for child in entries(children) {
            let item = find(child, name);
            if !truth(found) {
                found = item
            }
        }
    }
    found
}
fn named(root: Js, name: &str) -> Outcome {
    let found = find(root, name);
    if !truth(found) {
        return fail(&format!("no part {name}"));
    }
    Ok(found)
}
/// An entry with other parts for some variants, whose container starts from `reset`.
fn variants(base: Js, names: &str, reset: Js, parts: Js) -> Outcome {
    let entry = clone_value(base)?;
    put(entry, "source", text("measured"));
    let root = entry.need("root");
    let others = array();
    for item in each(root.need("parts"), "map") {
        let only = js!([format!("!variant:{names}"), ..listed(item.field("only"))]);
        append(others, js!({ ..item, only: only }))
    }
    spill(others, parts);
    put(root, "parts", others);
    append(
        change(root, "when"),
        rule(js!([format!("variant:{names}")]), reset),
    );
    Ok(entry)
}
/// A share of the length of the parent, and some more.
fn middle_of(percent: f64, plus: f64) -> Js {
    js!({
        kind: "lengthExpression",
        expression: {
            kind: "sum",
            terms: [
                { kind: "dimension", value: percent, unit: "percent" },
                { kind: "dimension", value: plus, unit: "dp" },
            ],
        },
    })
}

/// Without a callback Compose leaves no room for a finger around a box or a ring
/// (`minimumInteractiveComponentSize` only comes with one), and it takes 2 dp on each side.
fn only_shown(root: Js, look: Look, id: &str) -> Result<(), Js> {
    let whole = look.whole(id);
    let (width, height) = (whole.need("width"), whole.need("height"));
    append(
        change(root, "when"),
        on!(["is:shown-only=1"], {
            minWidth: width,
            minHeight: height,
            minInteractiveSize: 0,
        }),
    );
    append(
        change(named(root, "touch")?, "when"),
        on!(["is:shown-only=1"], { square: width }),
    );
    Ok(())
}
fn radio_button(look: Look) -> Outcome {
    extended(look.entry, |_, root| {
        only_shown(root, look, "part.radio_shown-compose")
    })
}

/// The box's outer size in the checkbox pictures (checkbox-compose-light@2x, row 24: the
/// border runs from 14 to 34 in the 48 dp frame): Compose centres its 2 dp stroke
/// (`CheckboxDefaults.StrokeWidth`) on an 18 dp square, so the box is 20 dp across.
const CHECKBOX_BOX: i32 = 20;

/// The box at its drawn size, and a disabled, checked box that keeps the color of the enabled
/// mark: `CheckboxDefaults` names a disabled mark color, but the pictures show the mark in
/// `checkedCheckmark` (in dark, #381e72 over the disabled box, not the surface).
fn checkbox(look: Look) -> Outcome {
    extended(look.entry, |_, root| {
        only_shown(root, look, "part.checkbox_shown-compose")?;
        let area = named(root, "box")?;
        put(area.need("style"), "square", CHECKBOX_BOX.js());
        // The mark's 24-unit grid spans the box and 2 dp around it, as Compose draws the check
        // and the dash. The box's border is inside its edge, so the grid reaches past it.
        let inset = |style: Js| {
            let border = style.need("border");
            -2. - if absent(border) {
                0.
            } else {
                as_number(border)
            }
        };
        put(named(root, "mark")?, "glyph", text("composeCheck"));
        put(named(root, "dash")?, "glyph", text("indeterminate"));
        for name in ["mark", "dash"] {
            let mark = named(root, name)?;
            put(
                mark.need("style"),
                "inset",
                numeric(inset(area.need("style"))),
            );
            let bordered = kept(area.need("when"), |one| {
                let style = one.need("style");
                need(style, "border");
                has(style, text("border"))
            });
            for one in entries(bordered) {
                push(
                    mark,
                    "when",
                    &[rule(
                        one.need("if"),
                        js!({ inset: inset(one.need("style")) }),
                    )],
                )
            }
        }
        let color = look.color("checkbox-compose-checked-disabled", "checkedCheckmark")?;
        for name in ["mark", "dash"] {
            push(
                named(root, name)?,
                "when",
                &[on!(["disabled"], { color: color })],
            )
        }
        Ok(())
    })
}

/// The glyphs of the table by name.
fn glyphs(look: Look) -> Outcome {
    let out = js!({
        // Compose's check, on the 24-unit grid of the mark: the centre lines of the 2 dp stroke in
        // checkbox-compose-checked-light@2x run along y = x + 6 and y = 22 − x in the box, from
        // about (3.6, 9.6) through (8, 14) to (16.5, 5.5); the grid starts 2 dp before the box.
        composeCheck: {
            viewBox: "0 0 24 24",
            d: "M5.6 11.6L10 16L18.5 7.5",
            stroke: 2,
            source: "measured",
        },
        composeDisc: rows::disc(),
        // The calendar of the button that goes back to it, on the 24-unit grid of an icon: the
        // edges in date-picker.input-compose-light@2x, columns 694 to 730 from row 162.
        composeCalendar: {
            viewBox: "0 0 24 24",
            d: "M3 6A2 2 0 0 1 5 4H6V2H8V4H16V2H18V4H19A2 2 0 0 1 21 6V20A2 2 0 0 1 19 22H5A2 2 0 0 1 3 20ZM5 9V20H19V9ZM7 11H9V13H7ZM11 11H13V13H11ZM15 11H17V13H15Z",
            source: "measured",
        },
    });
    progress::glyphs(look, out)?;
    Ok(out)
}
/// The text styles Compose uses and `material3` does not have.
fn texts(look: Look) -> Outcome {
    let title = |form: &str| {
        look.label(&format!("navigation-bar.{form}-compose"), 0)
            .need("text")
    };
    let (headline, large) = (title("two-rows"), title("large-flexible"));
    let display = look.saying("time-input-compose", "09")?.need("style");
    Ok(js!({
        headlineMedium: { style: headline, source: "measured" },
        displaySmall: { style: large, source: "measured" },
        displayMedium: { style: display, source: "measured" },
    }))
}

/// Whether a case got the minimum interactive size on a side it is smaller on. A composable
/// that is larger than its own frame otherwise holds a clickable one at its edge.
fn padded(geometry: Js, size: Js) -> bool {
    let (frame, own) = (geometry.need("frame"), geometry.need("ownFrame"));
    truth(own)
        && ["width", "height"]
            .iter()
            .any(|side| equal(frame.need(side), size) && number(own, side) < as_number(size))
}
/// Compose pads a clickable composable to `LocalMinimumInteractiveComponentSize`: a kind whose
/// cases the host measured larger than their own frame gets that minimum interactive size. A
/// case with a `tree` is one of the kind that its composable draws.
fn interactive_size(controls: Js, measured: Js, base: Js) -> Result<(), Js> {
    let size = measured
        .need("system")
        .need("minimumInteractiveComponentSize");
    let cases = measured.need("cases");
    for id in entries(keys(cases)) {
        let one = get(cases, id);
        if truth(one.need("tree")) {
            continue;
        }
        let kind = one.need("kind");
        let own = strict_get(controls, kind);
        let given = strict_get(base.need("controls"), kind);
        let known = if absent(own) { given } else { own };
        if !padded(one.need("geometry"), size) {
            continue;
        }
        let style = known.need("root").need("style");
        if equal(style.need("minInteractiveSize"), size) {
            continue;
        }
        let entry = if absent(own) {
            let entry = js!({ ..clone_value(given)?, source: "measured" });
            set(controls, kind, entry);
            entry
        } else {
            own
        };
        put(entry.need("root").need("style"), "minInteractiveSize", size)
    }
    Ok(())
}
/// The version of the library in the words of the host.
fn system(source: Js) -> Outcome {
    need(source, "match");
    let source = string_value(source);
    let prefix = "Compose Multiplatform ";
    for rest in source.split(prefix).skip(1) {
        let end = rest
            .find(|one: char| !one.is_ascii_digit() && one != '.')
            .unwrap_or(rest.len());
        if end > 0 {
            return Ok(text(&format!("{prefix}{}", &rest[..end])));
        }
    }
    let why = "Cannot read properties of null (reading '0')";
    Err(single(port("typeError"), text(why))?)
}

/// The whole table, from what the Compose host recorded.
pub(super) fn table(measured: Js, base: Js) -> Outcome {
    let tokens = &Tokens::new(base.need("colors"));
    let look = |entry: Js, base: Js| Look {
        entry,
        facts: measured,
        tokens,
        base,
    };
    let own = texts(look(NONE, base))?;
    let styles = js!({ ..base.need("text"), ..own });
    let known = js!({ ..base, text: styles });
    let controls = fresh();
    for (kind, build) in CONTROLS {
        let entry = base.need("controls").need(kind);
        put(controls, kind, build(look(entry, known))?)
    }
    interactive_size(controls, measured, base)?;
    let mut kinds: Vec<_> = entries(keys(controls)).map(string_value).collect();
    kinds.sort_unstable();
    let sorted = fresh();
    for kind in &kinds {
        let entry = controls.need(kind);
        // Compose measures and places everything in whole pixels. A text takes the next whole one.
        restyled(
            entry.need("root"),
            js!({ pixelSnapping: "round", textWidthRounding: "device-pixel" }),
        );
        put(sorted, kind, entry)
    }
    clone_value(js!({
        schemaVersion: 1,
        look: "compose",
        system: system(measured.need("source"))?,
        extends: "material3",
        sources: {
            measured: "rules/controls/measured/compose.v1.json (scripts/platforms/compose-host)",
            floatingBar: "https://android.googlesource.com/platform/frameworks/support/+/refs/heads/androidx-main/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/FloatingNavigationBar.kt",
        },
        colors: tokens.table,
        text: own,
        glyphs: glyphs(look(NONE, known))?,
        controls: sorted,
    }))
}

/// The record of Material's named shapes, with a line for each: `parts` are the groups of
/// `facts` it holds.
pub(super) fn shapes_record(facts: Js, source: Js, parts: Js) -> Outcome {
    let json =
        |value: Js| -> Result<String, Js> { Ok(string_value(single(port("serialize"), value)?)) };
    let mut groups = Vec::new();
    for part in entries(parts) {
        let group = strict_get(facts, part);
        let mut lines = Vec::new();
        for name in entries(keys(group)) {
            lines.push(format!("    {}: {}", json(name)?, json(get(group, name))?))
        }
        let name = string_value(part);
        groups.push(format!("  \"{name}\": {{\n{}\n  }}", lines.join(",\n")))
    }
    let (source, groups) = (json(source)?, groups.join(",\n"));
    Ok(text(&format!(
        "{{\n  \"schemaVersion\": 1,\n  \"source\": {source},\n{groups}\n}}\n"
    )))
}
