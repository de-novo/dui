//! The picture from an icon set an element stands for, such as Flutter `Icons.home`. The
//! model names the picture and says how it is drawn: with a glyph of an icon font, with
//! outlines, or, for a set only the operating system has, with neither.

use serde::{Deserialize, Serialize};

/// `color` is the ink and `fontSize` the size. A reader that finds none of the fonts draws a
/// placeholder with the name, never another font's glyph.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Symbol {
    pub set: SymbolSet,
    /// The published name in the set, such as `home_outlined` or `square.and.arrow.up`.
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glyph: Option<SymbolGlyph>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawing: Option<SymbolDrawing>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SymbolSet {
    /// Google's Material Icons, also in Flutter and Compose.
    MaterialIcons,
    /// Google's Material Symbols, a font with `FILL`, `GRAD`, `opsz` and `wght` axes.
    MaterialSymbols,
    CupertinoIcons,
    FlutterAnimatedIcons,
    /// Apple's symbols. Their license forbids copies, so the operating system draws them.
    SfSymbols,
    SegoeFluentIcons,
    /// A name of the installed icon theme (freedesktop Icon Naming Specification).
    Freedesktop,
    /// A glyph or drawing the application brings itself.
    Custom,
}

/// One character of an icon font.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SymbolGlyph {
    pub character: char,
    /// The families that have it, first choice first. May be empty when `asset` carries the
    /// font: a reader draws the glyph from that file, and a source that ships only the file
    /// need not know a family name.
    pub families: Vec<String>,
    /// The font file among the model's assets, when the source shipped it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset: Option<String>,
}

/// Filled outlines in a `width` by `height` space.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SymbolDrawing {
    pub width: f64,
    pub height: f64,
    pub paths: Vec<SymbolPath>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SymbolPath {
    /// SVG 2 path data.
    pub data: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub even_odd: bool,
}

/// The rules a JSON Schema cannot express, as `(field, message)`.
pub(super) fn problems(symbol: &Symbol) -> Vec<(String, &'static str)> {
    let mut found = Vec::new();
    if symbol.name.is_empty() {
        found.push(("name".into(), "must not be empty"));
    }
    if let Some(glyph) = &symbol.glyph {
        if (glyph.families.is_empty() && glyph.asset.is_none())
            || glyph.families.iter().any(String::is_empty)
        {
            found.push(("glyph/families".into(), "must name the icon font"));
        }
        let own = |asset: &String| asset.starts_with("asset-") && !asset.contains(['/', '\\']);
        if glyph.asset.as_ref().is_some_and(|asset| !own(asset)) {
            found.push(("glyph/asset".into(), "must be an asset of the model"));
        }
    }
    if let Some(drawing) = &symbol.drawing {
        if ![drawing.width, drawing.height]
            .iter()
            .all(|side| side.is_finite() && *side > 0.0)
        {
            found.push(("drawing".into(), "needs positive sides"));
        }
        for (index, path) in drawing.paths.iter().enumerate() {
            if path
                .opacity
                .is_some_and(|opacity| !(0.0..=1.0).contains(&opacity))
            {
                let field = format!("drawing/paths/{index}/opacity");
                found.push((field, "must lie between 0 and 1"));
            }
        }
    }
    if symbol.glyph.is_some() && symbol.drawing.is_some() {
        found.push(("drawing".into(), "cannot join a glyph"));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home() -> Symbol {
        // Flutter `Icons.home = IconData(0xe318, fontFamily: 'MaterialIcons')`.
        serde_json::from_value(serde_json::json!({
            "set": "material-icons", "name": "home",
            "glyph": {"character": "\u{e318}", "families": ["MaterialIcons"]}
        }))
        .unwrap()
    }

    #[test]
    fn a_glyph_symbol_reads_and_writes_unchanged() {
        let symbol = home();
        assert!(problems(&symbol).is_empty());
        assert_eq!(symbol.set, SymbolSet::MaterialIcons);
        let text = serde_json::to_string(&symbol).unwrap();
        assert_eq!(serde_json::from_str::<Symbol>(&text).unwrap(), symbol);
    }

    #[test]
    fn a_symbol_that_cannot_be_drawn_as_stated_is_a_problem() {
        let fields = |symbol: &Symbol| {
            problems(symbol)
                .into_iter()
                .map(|(field, _)| field)
                .collect::<Vec<_>>()
        };
        let mut unnamed = home();
        unnamed.name.clear();
        assert_eq!(fields(&unnamed), ["name"]);
        let mut outside = home();
        outside.glyph.as_mut().unwrap().asset = Some("../icons.ttf".into());
        assert_eq!(fields(&outside), ["glyph/asset"]);
        // The font file alone names the font; without it a family must.
        let mut file_only = home();
        let glyph = file_only.glyph.as_mut().unwrap();
        glyph.families.clear();
        glyph.asset = Some("asset-icons.ttf".into());
        assert!(fields(&file_only).is_empty());
        file_only.glyph.as_mut().unwrap().asset = None;
        assert_eq!(fields(&file_only), ["glyph/families"]);
        let mut blank = home();
        blank.glyph.as_mut().unwrap().families.push(String::new());
        assert_eq!(fields(&blank), ["glyph/families"]);
        let mut both = home();
        both.drawing = Some(SymbolDrawing {
            width: 0.0,
            height: 24.0,
            paths: vec![SymbolPath {
                data: "M0 0".into(),
                opacity: Some(2.0),
                even_odd: false,
            }],
        });
        assert_eq!(
            fields(&both),
            ["drawing", "drawing/paths/0/opacity", "drawing"]
        );
    }
}
