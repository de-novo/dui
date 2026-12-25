//! Tools only. Preserve member order and distinguish a missing result from a value.
#[path = "parts.rs"]
mod parts;
#[path = "content.rs"]
mod widgets;
use dui_native_map::{
    FactValue as F,
    inputs::{self, AREA, ElementInputs, INPUTS, groups, shapes},
};
use serde::Deserialize;
use serde_json::{Value as V, to_vec};

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Reader {
    Tables,
    Parts {
        action: parts::Parts,
    },
    Content,
    Widget {
        action: widgets::Widget,
    },
    Language,
    Localize,
    Candidates {
        prefixes: F,
    },
    Returned,
    Argument,
    Lookup,
    Resolve {
        theme: F,
    },
    Expand,
    Only {
        keys: Vec<String>,
    },
    Hex,
    Length {
        signed: Option<bool>,
        percent: Option<bool>,
    },
    Shape {
        kind: String,
        unit: Option<V>,
        options: F,
        element: ElementInputs,
    },
    Group {
        kind: String,
        element: ElementInputs,
    },
    TextTab,
    FontGap {
        action: String,
    },
    OutlineGap {
        size: Option<V>,
    },
}

impl Reader {
    pub fn reply(self, value: F) -> serde_json::Result<Vec<u8>> {
        let db = INPUTS
            .as_ref()
            .map_err(<serde_json::Error as serde::de::Error>::custom)?;
        let name = value.text().unwrap_or_default();
        use dui_native_map::content;
        match self {
            Self::Parts { action } => action.reply(&value, db),
            Self::Language => to_vec(&content::language(&value.to_json())),
            Self::Localize => to_vec(&content::localize(&value.to_json())),
            Self::Content => widgets::install(&value),
            Self::Widget { action } => action.reply(&value),
            Self::Candidates { prefixes } => to_vec(&content::candidates(&prefixes, name)),
            Self::Returned => to_vec(&content::returned(&value)),
            Self::Argument => to_vec(&content::argument(&value)),
            Self::Tables => {
                let kinds = AREA.kinds.iter().map(|k| k.name).collect::<Vec<_>>();
                let sets = AREA
                    .groups
                    .iter()
                    .map(|g| (g.name, g.unresolved))
                    .collect::<Vec<_>>();
                to_vec(&(
                    db,
                    kinds,
                    sets,
                    inputs::placement::siblings(),
                    inputs::frame_inputs(),
                ))
            }
            Self::Lookup => {
                let (candidates, family, defining) = db.lookup(name);
                let layer = dui_native_map::drawing::layers::is_layer_input(name);
                let arguments = db.arguments(&defining);
                to_vec(&(candidates, family, defining, layer, arguments))
            }
            Self::Resolve { theme } => {
                let facts = db.resolve(value.items(), &theme);
                let expanded = db.expand(&facts);
                to_vec(&(&facts, (expanded != facts).then_some(expanded)))
            }
            Self::Expand => to_vec(&db.expand(value.items())),
            Self::Only { keys } => {
                let names = keys.iter().map(String::as_str).collect::<Vec<_>>();
                to_vec(&shapes::only(&value.to_json(), &names).is_some())
            }
            Self::Hex => to_vec(&shapes::hex(&value.to_json())),
            Self::Length { signed, percent } => to_vec(&shapes::length(
                &value.to_json(),
                signed.unwrap_or(true),
                percent.unwrap_or(false),
            )),
            Self::Shape {
                kind,
                unit,
                options,
                element,
            } => to_vec(&shapes::read(
                &kind,
                &value,
                &unit.unwrap_or_default(),
                &options,
                &element,
            )),
            Self::Group { kind, element } => {
                to_vec(&groups::combine(&kind, value.items(), &element))
            }
            Self::FontGap { action } => to_vec(&inputs::font_gap(&action, &value.to_json())),
            Self::OutlineGap { size } => to_vec(&inputs::outline_gap(
                &value.to_json(),
                &size.unwrap_or_default(),
            )),
            Self::TextTab => to_vec(&groups::tab(&value.to_json())),
        }
    }
}
