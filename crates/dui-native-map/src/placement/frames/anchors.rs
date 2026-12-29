//! Supplementary views have separate anchors in their container and
//! their own coordinate space. Section headers can move all later items.
use super::*;
fn offset(v: &F, i: usize) -> f64 {
    if let F::List(list) = v {
        list.get(i).and_then(F::number).unwrap_or(0.)
    } else {
        val(v, ["x", "y"][i])
    }
}
fn share(edges: &F, i: usize) -> f64 {
    let has = |name: &str| {
        edges
            .items()
            .iter()
            .chain([edges])
            .filter_map(F::text)
            .any(|k| last(k) == name)
    };
    if has(BEFORE[i]) {
        0.
    } else if has(AFTER[i]) {
        1.
    } else {
        0.5
    }
}
pub(super) fn badge(node: &F, frame: Rect) -> Result<Piece<'_>> {
    let a = args(node);
    let container = args(a.at("containerAnchor"));
    let own = a.field("itemAnchor").map(args);
    let mut badge = Rect {
        size: size(node, frame.size)?,
        ..Rect::default()
    };
    for i in 0..2 {
        let at = frame.at[i]
            + frame.size[i] * share(container.at("edges"), i)
            + offset(container.at("absoluteOffset"), i)
            + offset(container.at("fractionalOffset"), i) * badge.size[i];
        let anchor = own.unwrap_or(container);
        let extra = own.map_or(0., |v| {
            offset(v.at("absoluteOffset"), i) + offset(v.at("fractionalOffset"), i) * badge.size[i]
        });
        badge.at[i] = at - badge.size[i] * share(anchor.at("edges"), i) + extra;
    }
    Ok(Piece {
        frame: badge,
        name: a.field("elementKind"),
        z: a.field("zIndex"),
        ..Piece::default()
    })
}
fn boundary(node: &F, content: Rect, container: Pair, i: usize) -> Result<Piece<'_>> {
    let a = args(node);
    let alignment = a.string("alignment").unwrap_or("top");
    let shares = match last(alignment) {
        "top" => [0.5, 0.],
        "bottom" => [0.5, 1.],
        "leading" => [0., 0.5],
        "trailing" => [1., 0.5],
        "topLeading" => [0., 0.],
        "topTrailing" => [1., 0.],
        "bottomLeading" => [0., 1.],
        "bottomTrailing" => [1., 1.],
        _ => {
            return Err(format!(
                "The alignment {alignment} of a header is not known"
            ));
        }
    };
    let mut frame = Rect {
        size: size(node, container)?,
        ..Rect::default()
    };
    for (j, fraction) in shares.into_iter().enumerate() {
        frame.at[j] = content.at[j] + (content.size[j] - frame.size[j]) * fraction;
        if i == j && a.at("extendsBoundary") != &F::Bool(false) {
            frame.at[j] += (fraction * 2. - 1.) * frame.size[j];
        }
        frame.at[j] += offset(a.at("absoluteOffset"), j);
    }
    Ok(Piece {
        frame,
        name: a.field("elementKind"),
        z: a.field("zIndex"),
        ..Piece::default()
    })
}
pub(super) fn boundaries(
    a: &F,
    content: Rect,
    container: Pair,
    i: usize,
    mut end: f64,
) -> Result<(Vec<Piece<'_>>, f64, f64)> {
    let mut headers = vec![];
    let mut by = 0_f64;
    for node in a.at("boundarySupplementaryItems").items() {
        let header = boundary(node, content, container, i)?;
        by = by.max(content.at[i] - header.frame.at[i]);
        end = end.max(header.frame.end(i));
        headers.push(header);
    }
    Ok((headers, by, end + by))
}
