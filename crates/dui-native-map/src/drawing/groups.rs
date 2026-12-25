//! Inputs are already grouped by the declaration that supplied them.
//! In particular, an Android drawable arrives as a resolved paint.
use super::{decoration, foreground};
use crate::{
    FactUnit,
    foundation::register::{GroupEntry, GroupKind, KindContext, Write},
};
use dui_core::source_model::StyleProperty as Property;
use serde_json::{Value as V, json};

pub static GROUPS: &[GroupKind] = &[
    GroupKind {
        name: "vectorViewport",
        unresolved: "A vector viewport needs its width and its height",
        combine: |items, c| from_facts(items, c, Group::Viewport),
    },
    GroupKind {
        name: "decorationFill",
        unresolved: "The gradient or the picture of the decoration is not resolved, or its color filter mixes by the opacity of a pixel",
        combine: |items, c| from_facts(items, c, Group::Decoration),
    },
    GroupKind {
        name: "androidForeground",
        unresolved: "The foreground is missing or not resolved, or its tint or gravity has no form in the model",
        combine: |items, c| from_facts(items, c, Group::Android),
    },
    GroupKind {
        name: "flutterForeground",
        unresolved: "A foreground decoration with a border, an image, corners or shadows has no form in the model",
        combine: |items, c| from_facts(items, c, Group::Flutter),
    },
];

#[derive(Clone, Copy)]
pub enum Group {
    Viewport,
    Decoration,
    Android,
    Flutter,
}

fn from_facts(items: &[GroupEntry<'_>], ctx: &KindContext<'_>, kind: Group) -> Option<Vec<Write>> {
    let entries = items.iter().map(|item| {
        if item.fact.unit != FactUnit::None {
            return None;
        }
        Some((
            item.rule.part.as_deref()?,
            item.fact.value.as_ref()?.to_json(),
        ))
    });
    let direction = json!(super::option(ctx, "direction"));
    let (property, result) = kind.combine(entries, &direction)?;
    Some(vec![Write {
        property,
        value: serde_json::from_value(result).ok()?,
    }])
}

impl Group {
    pub fn combine<'a>(
        self,
        entries: impl Iterator<Item = Option<(&'a str, V)>>,
        direction: &V,
    ) -> Option<(Property, V)> {
        let mut values = json!({});
        for entry in entries {
            let (part, value) = entry?;
            if matches!(self, Group::Viewport) && value.as_f64()? <= 0. {
                return None;
            }
            values[part] = value;
        }
        let values = &values;
        let pair = match self {
            Group::Viewport => {
                let px = |n: f64| json!({"unit":"px","value":n});
                let w = values["width"].as_f64()?;
                let h = values["height"].as_f64()?;
                let rect = json!({"x":px(0.),"y":px(0.),"width":px(w),"height":px(h)});
                (
                    Property::VectorViewBox,
                    json!({"kind":"clipShape","clips":[{"shape":{"xywh":rect}}]}),
                )
            }
            Group::Decoration => (Property::FillLayers, decoration::fill(values, direction)?),
            Group::Android => (
                Property::ForegroundLayers,
                foreground::android(values, direction)?,
            ),
            Group::Flutter => (
                Property::ForegroundLayers,
                foreground::flutter(values.get("decoration")?)?,
            ),
        };
        Some(pair)
    }
}
