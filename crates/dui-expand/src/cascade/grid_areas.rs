//! Compile a fully specified area matrix to the existing numeric grid lines.
//! The enclosing cascade has already chosen the winners for this viewport.
use super::{custom_declaration_raw_text, sm};
use sm::{StyleProperty as P, StyleValue as V};
use std::collections::BTreeMap;

type Bounds = [usize; 4];

fn matrix(raw: &str, rows: usize, cols: usize) -> Option<BTreeMap<&str, Bounds>> {
    if raw.len() > 65536 || rows == 0 || cols == 0 || rows.checked_mul(cols)? > 4096 {
        return None;
    }
    // Only literal, whitespace-separated cells. Reject escapes, comments,
    // concatenated dot/name runs and non-rectangular named regions.
    let mut input = raw;
    let mut areas = BTreeMap::<&str, (Bounds, usize)>::new();
    for row in 1..=rows {
        input = input.trim_start_matches([' ', '\t', '\n', '\r', '\x0c']);
        let quote = input.chars().next()?;
        if !matches!(quote, '\'' | '"') {
            return None;
        }
        let (line, tail) = input.get(1..)?.split_once(quote)?;
        if line.contains(['\n', '\r', '\x0c']) {
            return None;
        }
        input = tail;
        let mut cells = line.split_ascii_whitespace();
        for col in 1..=cols {
            let name = cells.next()?;
            if name.bytes().all(|c| c == b'.') {
                continue;
            }
            if !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
            {
                return None;
            }
            let (bounds, count) = areas
                .entry(name)
                .or_insert(([row, col, row + 1, col + 1], 0));
            bounds[1] = bounds[1].min(col);
            bounds[2] = row + 1;
            bounds[3] = bounds[3].max(col + 1);
            *count += 1;
        }
        if cells.next().is_some() {
            return None;
        }
    }
    if !input
        .trim_matches([' ', '\t', '\n', '\r', '\x0c'])
        .is_empty()
    {
        return None;
    }
    areas
        .into_iter()
        .map(|(name, (bounds, count))| {
            let [top, left, end, right] = bounds;
            ((end - top) * (right - left) == count).then_some((name, bounds))
        })
        .collect()
}

fn winning(element: &sm::Element, property: P) -> Option<(usize, &sm::StyleDeclaration)> {
    let mut values = element
        .style
        .iter()
        .enumerate()
        .filter(|(_, d)| d.property == property);
    let entry = values.next()?;
    (entry.1.when.is_none() && values.next().is_none()).then_some(entry)
}

fn tracks(element: &sm::Element, property: P) -> Option<usize> {
    let (_, d) = winning(element, property)?;
    let V::Tracks { tracks } = &d.value else {
        return None;
    };
    // No named lines, repeats or aliases that could change line resolution.
    let text = custom_declaration_raw_text(&d.from.text)?;
    if dui_css::value::grid_tracks(text).as_ref() != Some(&d.value) {
        return None;
    }
    Some(tracks.len())
}

const LINES: [P; 4] = [
    P::GridRowStart,
    P::GridColumnStart,
    P::GridRowEnd,
    P::GridColumnEnd,
];

fn placement(
    element: &sm::Element,
    areas: &BTreeMap<&str, Bounds>,
) -> Option<([usize; 4], Bounds)> {
    let mut indices = [0; 4];
    let mut name = None;
    for (i, property) in LINES.into_iter().enumerate() {
        let (index, d) = winning(element, property)?;
        let V::Unresolved {
            text,
            refinement: None,
            ..
        } = &d.value
        else {
            return None;
        };
        let (key, _) = d.from.text.split_once(':')?;
        let raw = custom_declaration_raw_text(&d.from.text)?;
        if !key.trim().eq_ignore_ascii_case("grid-area")
            || raw != text
            || name.is_some_and(|s| s != raw)
            || dui_css::value::grid_line_value(raw, true).as_ref() != Some(&d.value)
            || !dui_css::value::grid_area_lines(raw).is_some_and(|parts| parts == [raw; 4])
            || raw.starts_with('-') && raw.as_bytes().get(1).is_none_or(u8::is_ascii_digit)
            || raw.eq_ignore_ascii_case("default")
        {
            return None;
        }
        name = Some(raw);
        indices[i] = index;
    }
    Some((indices, *areas.get(name?)?))
}

fn resolve(element: &mut sm::Element, winners: &mut Vec<sm::UnmodeledStyle>) -> Option<()> {
    let index = winners
        .iter()
        .position(|w| w.css_property == "grid-template-areas")?;
    let declaration = &winners[index];
    let (key, _) = declaration.text.split_once(':')?;
    if !key.trim().eq_ignore_ascii_case("grid-template-areas")
        || element.unmodeled_style.iter().any(|w| {
            matches!(
                w.css_property.as_str(),
                "grid-template-areas" | "grid" | "grid-template"
            )
        })
        || !matches!(&winning(element, P::Display)?.1.value, V::Keyword { value } if value == "grid" || value == "inline-grid")
    {
        return None;
    }
    let areas = matrix(
        custom_declaration_raw_text(&declaration.text)?,
        tracks(element, P::GridTemplateRows)?,
        tracks(element, P::GridTemplateColumns)?,
    )?;
    let mut plans = Vec::new();
    for (i, node) in element.children.iter().enumerate() {
        if let sm::Node::Text(text) = node
            && text.parts.iter().all(|part| {
                matches!(part, sm::Expr::Literal { value }
                    if value.as_str().is_some_and(|v| v.bytes().all(|b| b.is_ascii_whitespace())))
            })
        {
            continue;
        }
        let sm::Node::Element(item) = node else {
            return None;
        };
        // The explicit tracks already supply the exact grid dimensions.
        // An auto-placed item does not refer to any of the generated names.
        if !item.style.iter().any(|d| LINES.contains(&d.property)) {
            continue;
        }
        let (indices, lines) = placement(item, &areas)?;
        plans.push((i, indices, lines));
    }
    if plans.is_empty() {
        return None;
    }
    // Commit only after every reference has a complete, definite placement.
    for (i, indices, lines) in plans {
        if let sm::Node::Element(item) = &mut element.children[i] {
            for (index, line) in indices.into_iter().zip(lines) {
                item.style[index].value = V::Number { value: line as f64 };
            }
        }
    }
    winners.remove(index);
    Some(())
}

pub(super) fn apply(node: &mut sm::Node, pending: &mut BTreeMap<String, Vec<sm::UnmodeledStyle>>) {
    if let sm::Node::Element(element) = node
        && let Some(winners) = pending.get_mut(&element.id)
    {
        resolve(element, winners);
    }
    for child in node.children_mut() {
        apply(child, pending);
    }
}
