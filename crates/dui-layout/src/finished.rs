//! Prototype: everything a painter needs of a finished layout, as one value that can be sent.

use crate::{
    BoxTree, LayoutError, LayoutInput, LengthUnits, LengthUnitsById, TextMeasurer,
    TextSelectionBoxes, TextStyle,
    drawing_text::{DrawingTextLayouts, lay_out_drawings},
    layout_model_with_units, text_selection_boxes,
    turns::turn,
};
use dui_core::source_model as sm;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FinishedLayout {
    pub input: LayoutInput,
    pub tree: BoxTree,
    /// Most elements share their units with others.
    units: Vec<LengthUnits>,
    units_of: BTreeMap<String, usize>,
    pub drawings: DrawingTextLayouts,
    pub selection: TextSelectionBoxes,
    pub settles: bool,
}

impl FinishedLayout {
    pub async fn of(
        source: &sm::SourceModel,
        input: LayoutInput,
        measurer: &mut dyn TextMeasurer,
    ) -> Result<Self, LayoutError> {
        let (tree, by_id) = layout_model_with_units(source, &input, measurer).await?;
        turn().await;
        let drawings = source
            .components
            .iter()
            .find(|entry| entry.id == tree.component)
            .map(|entry| lay_out_drawings(&entry.root, measurer))
            .unwrap_or_default();
        turn().await;
        let selection = text_selection_boxes(source, &input, &tree, measurer);
        let mut units: Vec<LengthUnits> = Vec::new();
        let units_of = by_id
            .into_iter()
            .map(|(id, own)| {
                let place = units.iter().position(|known| *known == own);
                let place = place.unwrap_or_else(|| {
                    units.push(own);
                    units.len() - 1
                });
                (id, place)
            })
            .collect();
        Ok(Self {
            input,
            tree,
            units,
            units_of,
            drawings,
            selection,
            settles: sm::settles(source),
        })
    }

    pub fn units(&self) -> LengthUnitsById {
        let all = self.units_of.iter();
        all.filter_map(|(id, place)| Some((id.clone(), *self.units.get(*place)?)))
            .collect()
    }

    /// Changes the font of every line, such as the name of its family.
    pub fn change_fonts(&mut self, change: &mut dyn FnMut(&mut TextStyle)) {
        let mut open = vec![&mut self.tree.root];
        while let Some(node) = open.pop() {
            for line in &mut node.text_lines {
                change(&mut line.style);
            }
            for anchor in node.block_ellipsis.iter_mut() {
                change(&mut anchor.style);
            }
            for anchor in &mut node.inline_ellipses {
                change(&mut anchor.style);
            }
            open.extend(&mut node.children);
        }
    }
}
