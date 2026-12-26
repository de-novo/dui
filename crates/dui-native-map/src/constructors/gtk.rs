//! Pango font descriptions from the chooser's observed row names.
use super::*;

fn plain(s: &str) -> String {
    s.to_lowercase().replace('-', "")
}
pub(crate) fn weight(word: &str) -> Option<f64> {
    Some(match word {
        "thin" => 100.,
        "ultralight" | "extralight" => 200.,
        "light" => 300.,
        "semilight" | "demilight" => 350.,
        "book" => 380.,
        "medium" => 500.,
        "semibold" | "demibold" => 600.,
        "bold" => 700.,
        "ultrabold" | "extrabold" => 800.,
        "heavy" | "black" => 900.,
        "ultrablack" | "extrablack" => 1000.,
        _ => return None,
    })
}
fn style(s: &str) -> bool {
    let word = plain(s);
    weight(&word).is_some()
        || matches!(
            word.as_str(),
            "normal"
                | "roman"
                | "oblique"
                | "italic"
                | "smallcaps"
                | "allsmallcaps"
                | "petitecaps"
                | "allpetitecaps"
                | "unicase"
                | "titlecaps"
                | "regular"
                | "ultracondensed"
                | "extracondensed"
                | "condensed"
                | "semicondensed"
                | "semiexpanded"
                | "expanded"
                | "extraexpanded"
                | "ultraexpanded"
        )
}
pub(crate) fn decimal(s: &str) -> Option<f64> {
    fn digits(t: &str) -> bool {
        !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit())
    }
    let valid = s
        .split_once('.')
        .map_or_else(|| digits(s), |(a, b)| digits(a) && digits(b));
    valid.then(|| s.parse().ok()).flatten()
}
pub(super) fn description(v: &F) -> Option<F> {
    let mut words: Vec<_> = v
        .text()?
        // ECMAScript whitespace includes the BOM but leaves NEL in a family name.
        .split(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
        .filter(|s| !s.is_empty())
        .collect();
    let size = words.last().and_then(|s| decimal(s));
    if size.is_some() {
        words.pop();
    }
    if size.is_some() && words.is_empty()
        || words
            .iter()
            .any(|s| s.starts_with(['@', '#']) || s.strip_suffix("px").and_then(decimal).is_some())
    {
        return None;
    }
    let mut end = words.len();
    while end > 1 && style(words[end - 1]) {
        end -= 1;
    }
    let family = words[..end].join(" ");
    let mut out = F::object([
        ("family", text(family.strip_suffix(',').unwrap_or(&family))),
        ("style", text(&words[end..].join(" "))),
    ]);
    if let Some(n) = size {
        out.put("size", num(n));
    }
    Some(out)
}
fn face(name: &F) -> F {
    let Some(font) = description(name).filter(|f| f.string("family") != Some("")) else {
        return name.clone();
    };
    let words: Vec<_> = font
        .string("style")
        .unwrap_or_default()
        .split_whitespace()
        .map(plain)
        .collect();
    let n = words.iter().find_map(|s| weight(s)).unwrap_or(400.);
    let mut fields = vec![
        F::List(vec![text("fontFamily"), font.at("family").clone()]),
        F::List(vec![text("fontWeight"), num(n)]),
    ];
    if let Some(s) = words
        .iter()
        .find(|s| matches!(s.as_str(), "oblique" | "italic"))
    {
        fields.push(F::List(vec![text("fontStyle"), text(s)]));
    }
    F::object([
        ("type", text("GtkFontFace")),
        ("declares", F::List(fields)),
        ("children", F::List(vec![name.clone()])),
    ])
}
pub(super) fn picker(v: &F) -> Option<F> {
    let font = description(v.at("name"))?;
    let mut out = F::object([]);
    if let Some(fonts) = v.field("fonts") {
        let style = font.string("style")?.to_owned();
        let wanted = plain(&format!(
            "{} {}",
            font.string("family")?,
            if style.is_empty() { "Regular" } else { &style }
        ));
        let rows = fonts.items();
        let at = rows
            .iter()
            .position(|s| s.text().is_some_and(|t| plain(t) == wanted))?;
        out.put("rows", F::List(rows[at..].iter().map(face).collect()));
    }
    out.assign("size", font.field("size"));
    Some(out)
}
