//! XML attributes have separate spans. Fold the shape's own children into
//! one declaration before resolving corner/stroke dependencies. Keep every
//! unrelated element separate and do not fetch or interpret source text.
use super::*;

fn stroke(facts: &[F]) -> Option<F> {
    let mut fields = Vec::new();
    let mut color = None;
    for fact in facts {
        if fact.string("path") == Some("R.attr.color") {
            if color.is_some() {
                return None;
            }
            color = Some(fact.clone());
        } else {
            fields.push(fact.clone());
        }
    }
    let mut fact = color?;
    fact.put("strokeFields", F::List(fields));
    fact.put(
        "strokeSources",
        F::List(facts.iter().map(|f| f.at("from").clone()).collect()),
    );
    Some(fact)
}

fn layered(nodes: &[F], rows: &mut [Vec<F>]) -> Option<()> {
    let first = nodes.first()?;
    let tag = first.string("tag")?;
    let source = first.field("opening")?;
    for (index, node) in nodes.iter().enumerate() {
        let owner = node.string("tag")?;
        let fields = rows.get_mut(index)?;
        let allowed_fields: &[&str] = match (tag, index, owner) {
            ("bitmap", 0, "bitmap") if nodes.len() == 1 => {
                &["src", "tileMode", "tileModeX", "tileModeY"]
            }
            ("layer-list", 0, "layer-list") if nodes.len() > 1 => &["paddingMode"],
            ("layer-list", _, "item")
                if node.at("parent").number() == Some(0.)
                    && fields
                        .iter()
                        .any(|field| field.string("path") == Some("R.attr.drawable")) =>
            {
                &["drawable", "left", "right", "top", "bottom", "start", "end"]
            }
            _ => return None,
        };
        // Reject competing size, gravity, tint and other unhandled attributes,
        // including ones for which no standalone rule was selected.
        for name in node.at("attributes").items() {
            allowed(name.text()?, allowed_fields)?;
        }
        for fact in fields {
            if fact.string("owner")? != owner {
                return None;
            }
            allowed(
                fact.string("path")?.strip_prefix("R.attr.")?,
                allowed_fields,
            )?;
            fact.put("drawableSource", node.field("opening")?.clone());
            if index > 0 {
                fact.put(
                    "container",
                    obj([("tag", text(tag)), ("opening", source.clone())]),
                );
            }
        }
    }
    for index in 1..rows.len() {
        let fields = std::mem::take(&mut rows[index]);
        rows[0].extend(fields);
    }
    Some(())
}

fn children(nodes: &[F], rows: &mut [Vec<F>]) -> Option<()> {
    let root = nodes.first()?;
    if matches!(root.string("tag")?, "layer-list" | "bitmap") {
        return layered(nodes, rows);
    }
    let source = root.field("opening")?;
    for field in rows.first_mut()? {
        field.put("drawableSource", source.clone());
    }
    let nested = root.string("tag")? == "inset";
    if nested {
        if nodes.len() == 1 {
            return Some(());
        }
        if nodes[1].string("tag")? != "shape"
            || nodes[1].at("parent").number() != Some(0.)
            || rows[0]
                .iter()
                .any(|fact| fact.string("path") == Some("R.attr.drawable"))
        {
            return None;
        }
        for mut fact in std::mem::take(&mut rows[1]) {
            fact.put("drawableSource", source.clone());
            rows[0].push(fact);
        }
    }
    let mut seen = Vec::new();
    let parent = if nested { 1. } else { 0. };
    for (i, node) in nodes.iter().enumerate().skip(if nested { 2 } else { 1 }) {
        if node.at("parent").number() != Some(parent) {
            return None;
        }
        let owner = node.string("tag")?;
        if seen.contains(&owner) {
            return None;
        }
        seen.push(owner);
        let fields = match owner {
            "corners" | "solid" => std::mem::take(&mut rows[i]),
            "stroke" => vec![stroke(&std::mem::take(&mut rows[i]))?],
            "gradient" | "padding" | "size" if !nested => continue,
            _ => return None,
        };
        for mut field in fields {
            field.put("drawableSource", source.clone());
            field.put("container", obj([("tag", text("shape"))]));
            rows[0].push(field);
        }
    }
    if seen.contains(&"gradient") && seen.contains(&"solid") {
        return None;
    }
    Some(())
}

pub(in crate::android) fn xml(input: &F) -> Option<F> {
    let nodes = input.at("nodes").items();
    allowed(
        nodes.first()?.string("tag")?,
        &["shape", "inset", "bitmap", "layer-list"],
    )?;
    let mut rows: Vec<_> = nodes
        .iter()
        .map(|node| node.at("facts").items().to_vec())
        .collect();
    if children(nodes, &mut rows).is_none() {
        // Keep the individual source spans for a failed declaration.
        for (row, node) in rows.iter_mut().zip(nodes) {
            *row = node.at("facts").items().to_vec();
            for fact in row {
                fact.put(
                    "problem",
                    text("The drawable's children do not form one supported drawable"),
                );
            }
        }
    }
    Some(F::List(rows.into_iter().map(F::List).collect()))
}
