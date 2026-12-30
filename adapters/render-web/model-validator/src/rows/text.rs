//! Text: spacing, painting of glyphs, line breaking, emphasis and the text box. Values and
//! scenes follow the text pictures of `src/pictures.ts`, cut to the 160x100 cell page and to
//! the fonts every capture machine has.
use super::{Case, Row, Table, is_screen_unit, row, small_length};
use crate::{
    css::{length_css, scalar, text, word},
    scene::{Decl, SceneNode, div, el, px},
    scenes::{over, stage},
    style, table,
};
use serde_json::{Value, json};

fn span(style: Vec<Decl>, text: &str) -> SceneNode {
    el("span", style).text(text)
}

/// A line of large text in the middle of the page.
fn words(style: Vec<Decl>, text: &str) -> SceneNode {
    let own = style! { fontSize: "30px", lineHeight: "40px", background: "#eeeeee" };
    stage([div(over(own, style)).target().text(text)])
}

fn moon(style: Vec<Decl>) -> SceneNode {
    words(style, "Ag jy Moon")
}

/// Text that wraps at least once in a narrow box.
fn lines(width: &str, style: Vec<Decl>, text: &str) -> SceneNode {
    let own = style! { width: width, background: "#eeeeee" };
    stage([div(own).and(style).target().text(text)])
}

fn shadows(layers: &[(i32, i32, i32, &str)]) -> Value {
    let layers: Vec<Value> = layers
        .iter()
        .map(|(x, y, blur, color)| {
            json!({ "x": px(*x), "y": px(*y), "blur": px(*blur), "color": color })
        })
        .collect();
    json!({ "kind": "textShadows", "layers": layers })
}

/// CSS Text Decoration 3 §4: CSS lists shadows front to back, the model back to front.
fn text_shadow_css(case: &Case) -> Vec<String> {
    let Some(layers) = case.value["layers"].as_array() else {
        let word = scalar(Some(case.value));
        return word
            .map(|word| format!("text-shadow: {word}"))
            .into_iter()
            .collect();
    };
    let layers: Vec<String> = layers
        .iter()
        .rev()
        .map(|layer| {
            let mut parts = ["x", "y", "blur"]
                .map(|part| length_css(&layer[part]))
                .to_vec();
            parts.extend(layer["color"].as_str().map(str::to_owned));
            parts.join(" ")
        })
        .collect();
    vec![format!("text-shadow: {}", layers.join(", "))]
}

/// CSS Fonts 5 §font-size-adjust: an optional metric before the number.
fn font_size_adjust_css(adjust: Option<&Value>, metric: Option<&Value>) -> Vec<String> {
    let Some(adjust) = adjust else {
        return Vec::new();
    };
    let amount = text(&adjust["value"]);
    let metric = word(metric).filter(|_| amount != "none");
    let metric = metric.map_or_else(String::new, |metric| format!("{metric} "));
    vec![format!("font-size-adjust: {metric}{amount}")]
}

fn spacing_rows() -> Table {
    table! {
        wordSpacing: row("8px", "2px", lines("150px", Vec::new(), "a bc def gh ij k"))
            .css("word-spacing"),
        textShadow: row(
            shadows(&[(3, 3, 0, "#ff0000")]),
            shadows(&[(-2, -2, 0, "#00aa00"), (0, 4, 2, "#0000ff")]),
            moon(style! { color: "#0000aa" }),
        ).draw(text_shadow_css).named("text-shadow"),
        textFillColor: row("#cc0000", "#00aa00", moon(Vec::new()))
            .css("-webkit-text-fill-color"),
        textStrokeWidth: row("2px", "1px", moon(style! { textStrokeColor: "#ff0000" }))
            .css("-webkit-text-stroke-width"),
        textStrokeColor: row("#ff0000", "#0000ff", moon(style! { textStrokeWidth: "2px" }))
            .css("-webkit-text-stroke-color"),
        textMask: row("disc", "square", moon(Vec::new())).css("-webkit-text-security"),
        fontSizeAdjust: row(0.7, 0.4, moon(Vec::new()))
            .numbers(0.7, 0.4)
            .draw(|case| {
                font_size_adjust_css(Some(case.value), case.own("fontSizeAdjustMetric"))
            })
            .named("font-size-adjust"),
        fontSizeAdjustMetric: row(
            "cap-height", "ex-height", moon(style! { fontSizeAdjust: 0.7 }),
        ).draw(|case| {
            font_size_adjust_css(case.own("fontSizeAdjust"), Some(case.value))
        }).named("font-size-adjust"),
    }
}

fn breaking_rows() -> Table {
    let hyphenated = |style: Vec<Decl>| {
        let own = style! { contentLanguage: "\"en\"" }
            .into_iter()
            .chain(style);
        lines(
            "104px",
            own.collect(),
            "extra\u{ad}ordinary docu\u{ad}mentation",
        )
    };
    let vertical = div(style! { height: "90px", background: "#eeeeee" }).with([
        div(style! { background: "#ddddff", paddingTop: "6px", paddingStart: "10px" })
            .text("Ab cd"),
        div(style! { background: "#ffdddd", width: "30px" }).text("xy"),
    ]);
    let combined = div(style! {
        writingMode: "vertical-rl", height: "90px", background: "#ddddff",
    })
    .with([
        span(Vec::new(), "ab"),
        span(style! { background: "#ffdddd" }, "12").target(),
        span(Vec::new(), "cd"),
    ]);
    let turned = span(
        style! { writingDirection: "rtl", background: "#ddddff" },
        "abc 12 def",
    );
    table! {
        // `none` first, so that `auto` is set against it: the soft hyphens break the words
        // under `auto` as well, also where Chrome has no hyphenation dictionary (Linux without
        // the downloaded component), so the cell checks the same on every machine. The text's
        // language is the model's `contentLanguage`, which both Chrome and dui hyphenate by.
        hyphenation: row("none", "manual", hyphenated(Vec::new())).css("hyphens"),
        hyphenationCharacter: row(
            "\"=\"", "\"~~\"", hyphenated(style! { hyphenation: "manual" }),
        ).css("hyphenate-character"),
        lineBreakStrictness: row(
            "anywhere", "auto", lines("70px", Vec::new(), "abcdefghijklmnopq"),
        ).css("line-break"),
        // CSS Text 3 §2.1: case mapping follows the content language, and `i` maps to a dotted
        // capital in Turkish.
        contentLanguage: row(
            "\"tr\"", "\"en\"", words(style! { textTransform: "uppercase" }, "iki ii"),
        ).css("-webkit-locale"),
        // `center` first: `end` and `right` align a left-to-right last line alike.
        textAlignLast: row(
            "center", "end", lines("150px", Vec::new(), "some text on two lines"),
        ).css("text-align-last"),
        textJustify: row("none", "inter-character", lines(
            "150px", style! { textAlign: "justify" }, "some text which fills three lines",
        )).css("text-justify"),
        textAutospace: row(
            "no-autospace", "normal", words(style! { fontSize: "24px" }, "国abc国12国"),
        ).css("text-autospace"),
        // Latin text lies sideways in vertical-rl too, so sideways-rl draws it the same.
        writingMode: row("vertical-rl", "horizontal-tb", stage([vertical.target()]))
            .css("writing-mode")
            .unless("sideways-rl", "horizontal-tb"),
        verticalGlyphOrientation: row("upright", "sideways", words(
            style! { writingMode: "vertical-rl", height: "90px" }, "Ab 12",
        )).css("text-orientation"),
        combinedUprightText: row("all", "none", stage([combined])).css("text-combine-upright"),
        // The span is the whole run, so isolating it as well changes nothing here.
        bidiMode: row("bidi-override", "normal", stage([
            div(Vec::new()).with([span(Vec::new(), "1 car "), turned.target()]),
        ])).css("unicode-bidi").unless("isolate-override", "normal"),
    }
}

fn emphasis_rows() -> Table {
    let marked = |style: Vec<Decl>| {
        let own = style! { lineHeight: "56px" }.into_iter().chain(style);
        words(own.collect(), "Agj xy")
    };
    let boxed = |style: Vec<Decl>| {
        let own = style! { lineHeight: "60px", background: "#ddddff" };
        words(own.into_iter().chain(style).collect(), "Agx jy")
    };
    let inline = style! { display: "inline-block", width: "50px", background: "#ddddff" };
    table! {
        textEmphasisMark: row("filled dot", "open triangle", marked(Vec::new()))
            .css("text-emphasis-style"),
        textEmphasisColor: row(
            "#ff0000", "#0000ff", marked(style! { textEmphasisMark: "filled circle" }),
        ).css("text-emphasis-color"),
        // Left and right place the marks only in vertical text.
        textEmphasisPosition: row(
            "under right", "over right", marked(style! { textEmphasisMark: "filled circle" }),
        ).css("text-emphasis-position").unless("under left", "over right"),
        // The padding keeps a parent's trim from reaching the target's lines.
        textBoxTrim: row("both", "none", boxed(style! { paddingTop: "2px" })).css_words(
            "text-box-trim",
            &[("start", "trim-start"), ("end", "trim-end"), ("both", "trim-both")],
        ),
        textBoxEdge: row("cap alphabetic", "text text", boxed(style! { textBoxTrim: "both" }))
            .css("text-box-edge"),
        // `first` first: an inline block's `auto` baseline is its last.
        baselineSource: row("first", "last", stage([
            div(style! { background: "#eeeeee" }).with([
                span(Vec::new(), "A "),
                span(inline, "one two").target(),
                span(Vec::new(), " B"),
            ]),
        ])).css("baseline-source"),
    }
}

/// One CSS longhand takes two logical edges. A single CSS length would shorten both ends, so
/// the reference spells out the untouched zero edge.
fn inset_row() -> Row {
    let underlined = style! {
        fontSize: "24px", lineHeight: "48px", paddingStart: "16px", paddingEnd: "16px",
        whiteSpace: "nowrap", textDecorationLine: "underline", textDecorationColor: "#bd1427",
        textDecorationThickness: "6px", textDecorationSkipInk: "none",
        textUnderlineOffset: "6px",
    };
    row("16px", "0px", words(underlined, "Morning"))
        .small_lengths()
        // At 390px the shared 0.5vw example moves fewer than two pixels. Keep even the smallest
        // effect distinct under the picture comparison.
        .amounts(|unit| {
            Some(if is_screen_unit(unit) {
                1.5
            } else {
                small_length(unit)
            })
        })
        .draw(|case| {
            let sides = ["textDecorationInsetStart", "textDecorationInsetEnd"];
            if sides.iter().all(|side| case.word(side) == Some("auto")) {
                return vec!["text-decoration-inset: auto".to_owned()];
            }
            let [start, end] =
                sides.map(|side| case.text(side).unwrap_or_else(|| "0px".to_owned()));
            vec![format!("text-decoration-inset: {start} {end}")]
        })
        .mapping("adapter combines the logical start and end lengths as text-decoration-inset, with auto applying to both edges")
}

pub fn rows() -> Table {
    let insets = table! {
        textDecorationInsetStart: inset_row(),
        textDecorationInsetEnd: inset_row(),
    };
    [spacing_rows(), breaking_rows(), emphasis_rows(), insets]
        .into_iter()
        .flatten()
        .collect()
}
