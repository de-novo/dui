//! Fixed table tracks with first-row length constraints (CSS 2 §17.5.2.1).
//! Complex grids retain the intrinsic approximation and unresolved evidence.
use super::*;
use sm::StyleProperty as P;

#[derive(Clone, Debug)]
pub(super) struct Tracks {
    widths: Vec<Option<f64>>,
    x: f64,
    y: f64,
}

fn spacing_axis(
    expression: &sm::LengthExpressionNode,
    env: LayoutEnvironment,
    font: f64,
) -> Option<f64> {
    let px = length_expression_px(expression, env, font, None, None)?;
    (px.is_finite() && (px as f32).is_finite()).then_some(px.max(0.0))
}

fn spacing(value: &sm::StyleValue, env: LayoutEnvironment, font: f64) -> Option<(f64, f64)> {
    let sm::StyleValue::BorderSpacing {
        horizontal,
        vertical,
    } = value
    else {
        return None;
    };
    Some((
        spacing_axis(horizontal, env, font)?,
        spacing_axis(vertical, env, font)?,
    ))
}

fn children(element: &sm::Element) -> impl Iterator<Item = Option<&sm::Element>> {
    element
        .children
        .iter()
        .filter(|n| !whitespace_only_text(n))
        .map(|n| match n {
            sm::Node::Element(e) => Some(e),
            _ => None,
        })
}

pub(super) fn tracks(
    table: &sm::Element,
    style: &ComputedStyle,
    env: LayoutEnvironment,
) -> Option<Tracks> {
    let _ = table;
    if keyword(&style.values, P::TableLayout) != Some("fixed")
        || !matches!(style.values.get(&P::Width), Some(sm::StyleValue::Length{value,..}) if *value >= 0.0 && value.is_finite())
    {
        return None;
    }
    let font = specified_font_size_of(style, env, env.root_font_size);
    let (x, y) = if keyword(&style.values, P::BorderCollapse) == Some("collapse") {
        (0.0, 0.0)
    } else if let Some(value) = style.values.get(&P::BorderSpacing) {
        spacing(value, env, font)?
    } else if style.unresolved_values.contains_key(&P::BorderSpacing) {
        return None;
    } else {
        // CSS 2.1 §17.6.1: the initial value is zero. Unlike the former raw-text
        // evidence, an absent typed winner is unambiguous once expansion has cascaded
        // the property; a winning but unproven declaration is handled above.
        (0.0, 0.0)
    };
    let mut widths = Vec::new();
    let mut rows = Vec::new();
    for child in children(table) {
        let child = child?;
        let child_style = compute_style(&child.style, style, env);
        match table_role(child, &child_style)? {
            TableRole::Row => rows.push((child, child_style)),
            TableRole::HeaderGroup | TableRole::RowGroup | TableRole::FooterGroup => {
                let role = table_role(child, &child_style)?;
                if (role == TableRole::HeaderGroup && !rows.is_empty())
                    || (role == TableRole::FooterGroup && rows.is_empty())
                {
                    return None;
                }
                for row in children(child) {
                    let row = row?;
                    let row_style = compute_style(&row.style, &child_style, env);
                    if table_role(row, &row_style) != Some(TableRole::Row) {
                        return None;
                    }
                    rows.push((row, row_style));
                }
            }
            TableRole::Cell | TableRole::Caption | TableRole::Column | TableRole::Table => {
                return None;
            }
        }
    }
    for (index, (row, row_style)) in rows.into_iter().enumerate() {
        let mut count = 0;
        for cell in children(row) {
            let cell = cell?;
            let cell_style = compute_style(&cell.style, &row_style, env);
            if table_role(cell, &cell_style) != Some(TableRole::Cell)
                || cell
                    .props
                    .keys()
                    .any(|k| k.eq_ignore_ascii_case("colspan") || k.eq_ignore_ascii_case("rowspan"))
            {
                return None;
            }
            count += 1;
            if index != 0 {
                continue;
            }
            let width = match cell_style.values.get(&P::Width) {
                None => None,
                Some(sm::StyleValue::Keyword { value }) if value == "auto" => None,
                width => {
                    let px = non_percent_style_length_px(
                        width,
                        env,
                        specified_font_size_of(&cell_style, env, font),
                    )?;
                    let extras = cell_horizontal_extras(&cell_style, env);
                    Some(
                        if keyword(&cell_style.values, P::BoxSizing) == Some("border-box") {
                            px.max(extras)
                        } else {
                            px + extras
                        },
                    )
                }
            };
            widths.push(width);
        }
        if count != widths.len() || count == 0 {
            return None;
        }
    }
    (!widths.is_empty()).then_some(Tracks { widths, x, y })
}

impl Tracks {
    pub(super) fn minimum(&self) -> f64 {
        self.widths.iter().flatten().sum::<f64>() + self.x * (self.widths.len() + 1) as f64
    }

    pub(super) fn widths(&self, available: f64) -> Vec<f64> {
        let count = self.widths.iter().filter(|w| w.is_none()).count();
        let remainder = (available - self.minimum()).max(0.0);
        if count == 0 {
            let extra = remainder / self.widths.len() as f64;
            self.widths
                .iter()
                .map(|w| w.unwrap_or_default() + extra)
                .collect()
        } else {
            self.widths
                .iter()
                .map(|w| w.unwrap_or(remainder / count as f64))
                .collect()
        }
    }

    pub(super) fn prepare(
        &self,
        tree: &mut TaffyTree<LeafContext>,
        rows: &[NodeId],
    ) -> Result<(), LayoutError> {
        for (index, &row) in rows.iter().enumerate() {
            let mut style = tree.style(row)?.clone();
            style.gap.width = LengthPercentage::length(self.x as f32);
            style.padding.left = style.gap.width;
            style.padding.right = style.gap.width;
            style.padding.top = LengthPercentage::length(self.y as f32);
            if index + 1 == rows.len() {
                style.padding.bottom = style.padding.top;
            }
            style.grid_template_columns = self
                .widths
                .iter()
                .map(|width| {
                    let track = match width {
                        Some(px) => taffy::style_helpers::length(*px),
                        None => flex(1.0),
                    };
                    taffy::GridTemplateComponent::Single(track)
                })
                .collect();
            tree.set_style(row, style)?;
            for cell in tree.children(row)? {
                let mut style = tree.style(cell)?.clone();
                style.size.width = Dimension::auto();
                style.min_size.width = LengthPercentageAuto::length(0.0);
                style.max_size.width = LengthPercentageAuto::auto();
                tree.set_style(cell, style)?;
            }
        }
        Ok(())
    }
}
