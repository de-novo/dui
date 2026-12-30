//! Typesetting with CSS properties of its own: ruby annotations (CSS Ruby 1), formulas (MathML
//! Core), text fitted to its line (CSS Text 5), drop caps (CSS Inline 3) and the faces of a
//! font. The scenes are those of the pictures in `src/pictures.ts`.
use super::{Case, Table, is_screen_unit, row};
use crate::{
    Result,
    css::{amount, js, text},
    scene::{Decl, SceneNode, decl, div, el},
    scenes::{over, stage},
    style, table,
};

fn span(text: &str) -> SceneNode {
    el("span", Vec::new()).text(text)
}

/// `text-fit`: the fit with the limit on the side the text changes to, which CSS takes as a
/// percentage of the font size; `1em` is that size. Another length is that percentage by typed
/// arithmetic: `calc(100% * (length / 1em))` (CSS Values 4 §10.9).
fn text_fit_css(case: &Case) -> Vec<String> {
    let Some(fit) = case.word("textFit") else {
        return Vec::new();
    };
    let limit = if fit.starts_with("grow") {
        "textFitMaximumSize"
    } else {
        "textFitMinimumSize"
    };
    let limit = case
        .own(limit)
        .filter(|own| own["kind"] != "keyword" && !fit.starts_with("grow-shrink"))
        .and_then(|own| case.text(limit).map(|css| (own, css)));
    let share = limit.map(|(own, css)| match own["unit"].as_str() {
        Some("percent") => format!(" {css}"),
        Some("em") => format!(" {}%", js(amount(own) * 100.0)),
        _ => format!(" calc(100% * ({css} / 1em))"),
    });
    vec![format!("text-fit: {fit}{}", share.unwrap_or_default())]
}

/// A text-fit limit of `share` times the font size in `unit`, about: a glyph is about half an
/// em wide and its capital about 0.7 em high.
///
/// Limits in units of the screen stay apart from their contrast in both views (390 and 1440 px
/// wide). A shrinking limit holds the text back between the size that fits the line (about 6
/// px) and the font size (20 px): 2 such units hold it in the narrow view and their contrast in
/// the wide one. A growing limit lies above the font size and below the size that fills the
/// line; units of the screen not named keep their example.
fn fit_amount(unit: &str, share: f64) -> Option<f64> {
    if is_screen_unit(unit) {
        return match unit {
            _ if share < 1.0 => Some(2.0),
            "vmax" | "cqmax" => Some(2.5),
            "vmin" | "cqmin" => Some(6.0),
            _ => None,
        };
    }
    Some(match unit {
        "percent" => share * 100.0,
        "em" | "rem" | "ic" | "ric" | "lh" | "rlh" => share,
        "ch" | "ex" | "rch" | "rex" => share * 2.0,
        "cap" | "rcap" => share * 1.4,
        "px" | "dp" | "sp" => share * 16.0,
        "pt" => share * 12.0,
        _ => return None,
    })
}

fn fit_rows() -> Table {
    // The long line needs less than half its size to fit, so both limits hold it back.
    let grown = || {
        stage([
            div(style! { width: "150px", background: "#eeeeee", textFit: "grow" })
                .target()
                .text("short"),
        ])
    };
    let shrunk = stage([div(style! {
        width: "80px", background: "#ddddff", whiteSpace: "nowrap", textFit: "shrink",
    })
    .target()
    .text("a much longer line of text")]);
    let rows: Table = table! {
        textFit: row("grow", "none", grown()),
        textFitMaximumSize: row("150%", "120%", grown())
            .amounts(|unit| fit_amount(unit, 1.5))
            .times(0.8),
        textFitMinimumSize: row("80%", "50%", shrunk)
            .amounts(|unit| fit_amount(unit, 0.8))
            .times(0.6),
    };
    rows.into_iter()
        .map(|(property, row)| (property, row.draw(text_fit_css).named("text-fit")))
        .collect()
}

/// `initial-letter`: the size, and the sink when one is given. A size of `normal` has no sink.
fn initial_letter_css(case: &Case) -> Vec<String> {
    let size = case.own("initialLetterSize");
    let Some(size) = size.filter(|size| size["kind"] == "number") else {
        return vec!["initial-letter: normal".to_owned()];
    };
    let sink = case.own("initialLetterSink");
    let sink = sink.map_or_else(String::new, |sink| format!(" {}", text(&sink["value"])));
    vec![format!("initial-letter: {}{sink}", text(&size["value"]))]
}

/// The first letter sinks into as many lines as its size, or as its sink when one is given.
fn drop_cap_rows() -> Table {
    // A paragraph whose `::first-letter` box is the cell's target.
    let paragraph = |style: Vec<Decl>| {
        let own = style! { color: "#c02020" }.into_iter().chain(style);
        let mut paragraph = el(
            "p",
            style! { marginTop: "0px", width: "150px", fontSize: "12px", lineHeight: "15px" },
        )
        .text(&format!("Hello {}", ["aa"; 20].join(" ")));
        let letter = el("dui:first-letter", own.collect()).target();
        paragraph.generated_boxes.push(("firstLetter", letter));
        stage([paragraph])
    };
    let rows: Table = table! {
        initialLetterSize: row(3, 2, paragraph(Vec::new()))
            .numbers(3.0, 2.0)
            .unless("normal", 2),
        initialLetterSink: row(2, 1, paragraph(style! { initialLetterSize: 3 }))
            .numbers(2.0, 1.0),
    };
    rows.into_iter()
        .map(|(property, row)| {
            (
                property,
                row.draw(initial_letter_css).named("initial-letter"),
            )
        })
        .collect()
}

/// The two one-face families have the same normal glyphs. Only the caps family has smcp and
/// c2sc. Use the other face to make synthesis observable.
fn face_rows() -> Result<Table> {
    let scene = |file: &str, family: &str, style: Vec<Decl>, text: &str| {
        let own = style! { fontFamily: family, fontSize: "30px", lineHeight: "40px" };
        stage([div(over(own, style)).target().text(text)]).font(file, family)
    };
    let boxes = |style, text| scene("cell-boxes.ttf", "DuiCellBoxes", style, text);
    let bold = style! { fontWeight: 700, fontSize: "90px", lineHeight: "96px" };
    Ok(table! {
        // This face has separate default, light and dark palettes in its CPAL table.
        fontPalette: row("dark", "normal", scene(
            "cell-palette.ttf", "DuiCellPalette", Vec::new(), "Ab 1e",
        )?).css("font-palette"),
        fontVariantCaps: row("small-caps", "normal", scene(
            "cell-caps.ttf", "DuiCellCaps", Vec::new(), "Ab 1e",
        )?)
            .css("font-variant-caps")
            .unless("all-small-caps", "normal")
            .unless("unicase", "normal"),
        fontSynthesisSmallCaps: row(
            "none", "auto", boxes(style! { fontVariantCaps: "small-caps" }, "Ab 1e")?,
        ).css("font-synthesis-small-caps"),
        // At 30px synthetic bold moves the edge less than one pixel.
        fontSynthesisWeight: row("none", "auto", boxes(bold, "Ab")?)
            .css("font-synthesis-weight"),
        fontSynthesisStyle: row(
            "none", "auto", boxes(style! { fontStyle: "italic" }, "Ab 1e")?,
        ).css("font-synthesis-style"),
    })
}

fn ruby_rows() -> Table {
    let annotated = || {
        let ruby = el("ruby", style! { background: "#ddddff" }).with([
            span("ab"),
            el("rt", style! { fontSize: "12px" }).text("long note"),
        ]);
        stage([div(style! { fontSize: "24px", lineHeight: "60px" }).with([
            span("xx"),
            ruby.target(),
            span("yy"),
        ])])
    };
    table! {
        rubyPosition: row("under", "over", annotated()).css("ruby-position"),
        rubyAlign: row("start", "center", annotated()).css("ruby-align"),
        // The annotated base stands alone, with no spaces beside it to overhang.
        rubyOverhang: row("none", "auto", annotated())
            .css("ruby-overhang")
            .unless("spaces", "auto"),
    }
}

/// Formulas in a face with a MATH table of its own (cell-math.ttf), whose superscript shifts
/// differ by 0.4em between normal and cramped, whatever fonts the machine has. The parts carry
/// what the user agent sheet of MathML Core declares for them.
fn math_rows() -> Result<Table> {
    let part = || style! { fontSize: "math", mathStyle: "compact" };
    let top = || style! { fontSize: "28px", fontFamily: "DuiCellMath", mathDepth: 0 };
    let deeper = |depth: &str| el("mn", part()).and([decl("mathDepth", depth)]);
    let inside =
        |tag: &str, children: [SceneNode; 2]| el(tag, style! { fontSize: "math" }).with(children);
    let fraction = inside(
        "mfrac",
        [deeper("auto-add").text("1"), deeper("auto-add").text("2")],
    );
    let one = || el("mn", Vec::new()).text("1");
    let power = inside("msup", [one(), deeper("add(1)").text("2")]);
    let level = inside("msup", [one(), el("mn", part()).target().text("2")]);
    let face = |formula: SceneNode| stage([formula]).font("cell-math.ttf", "DuiCellMath");
    let outer = over(part(), top());
    Ok(table! {
        // Compact formulas set the parts of a fraction one script level smaller.
        mathStyle: row("normal", "compact", face(
            el("math", top()).target().with([fraction]),
        )?).css("math-style"),
        // Every level deeper is smaller by the scale of the font.
        mathDepth: row("add(2)", 0, face(el("math", outer).with([level]))?).css("math-depth"),
        // Compact superscripts are raised by the font's cramped shift.
        mathShift: row("compact", "normal", face(
            el("math", top()).target().with([power]),
        )?).css("math-shift"),
    })
}

pub fn rows() -> Result<Table> {
    let mut rows = face_rows()?;
    rows.extend(math_rows()?);
    for table in [ruby_rows(), drop_cap_rows(), fit_rows()] {
        rows.extend(table);
    }
    Ok(rows)
}
