use super::*;
pub const UNITS: [&str; 10] = [
    "ch", "ex", "cap", "ic", "lh", "rch", "rex", "rcap", "ric", "rlh",
];
const ORDINARY: [&str; 24] = [
    "px", "rem", "em", "pt", "vw", "vh", "svw", "svh", "lvw", "lvh", "dvw", "dvh", "vmin", "vmax",
    "cqw", "cqh", "cqi", "cqb", "cqmin", "cqmax", "sp", "clamp", "token", "inherit",
];
pub const NEGATIVES: [(&str, &str, &str); 2] = [
    ("missing", "Absent metric proof face", "missing face"),
    ("latin", "Roboto Mono", "missing metric glyph"),
];
pub fn forms(p: &str) -> impl Iterator<Item = &'static str> {
    UNITS
        .into_iter()
        .filter(move |u| !(p == "caretHeight" && *u == "lh"))
        .chain(
            ORDINARY
                .into_iter()
                .filter(move |_| matches!(p, "lensFocusOffsetX" | "caretCornerRadius")),
        )
}
pub fn label(unit: &str) -> String {
    match unit {
        "clamp" | "token" | "inherit" => unit.to_string(),
        _ => format!("length:{unit}"),
    }
}
fn context<'a>(node: &V, report: &'a V) -> Result<&'a V> {
    let row = &report["fontUnits"][string(&node["id"])?];
    require!(
        row.get("unavailable").is_none(),
        "unverified face or glyphs"
    );
    let family = &declaration(node, "fontFamily")?["value"];
    let size = &declaration(node, "fontSize")?["value"];
    require!(
        family["kind"] == "keyword"
            && string(&family["value"])?.trim_matches(['\'', '"']) == "Droid Sans Fallback"
            && row["family"] == "Droid Sans Fallback",
        "wrong font family"
    );
    require!(
        matches!(form(size).as_str(), "length:dp" | "length:px")
            && number(&row["size"])? == number(&size["value"])?
            && number(&row["size"])? > 0.,
        "wrong font size"
    );
    for u in UNITS {
        require!(number(&row[u])? > 0., format!("missing measured {u}"))
    }
    Ok(row)
}
fn visit<'a>(
    node: &'a V,
    prop: &str,
    ids: &mut BTreeSet<String>,
    found: &mut Vec<&'a V>,
) -> Result {
    require!(
        ids.insert(string(&node["id"])?.into()) && node.get("unresolvedStyle").is_none(),
        "duplicate or unresolved node"
    );
    for d in arr(&node["style"])? {
        let key = string(&d["property"])?;
        require!(
            matches!(key, "fontFamily" | "fontSize")
                || ![
                    "font",
                    "lineHeight",
                    "lineSpacing",
                    "textScale",
                    "zoom",
                    "writingMode"
                ]
                .iter()
                .any(|s| key.starts_with(s)),
            "requires plain horizontal text"
        );
    }
    if !writes(node, prop)?.is_empty() {
        found.push(node)
    }
    for c in arr(&node["children"])? {
        visit(c, prop, ids, found)?
    }
    Ok(())
}
pub struct Variant {
    pub form: String,
    pub doc: V,
    pub removed: V,
    pub basis: Option<f64>,
    pub amount: Option<f64>,
}
pub fn variants(
    doc: &V,
    off: &V,
    property: &str,
    id: &str,
    report: &V,
    v: View,
) -> Result<Vec<Variant>> {
    ready(report)?;
    let root = tree(doc);
    let mut found = vec![];
    visit(root, property, &mut BTreeSet::new(), &mut found)?;
    require!(
        found.len() == 1 && found[0]["id"] == id,
        "ambiguous metric target"
    );
    let node = found[0];
    let own = context(node, report)?;
    let base = context(root, report)?;
    for u in &UNITS[..5] {
        require!(
            number(&own[format!("r{u}")])? == number(&base[*u])?,
            "wrong root metric"
        )
    }
    if property == "caretWidth" {
        let bar = single(bars(report)?.into_iter(), "expected one expanded caret")?;
        require!(
            same_numbers(&report["fontUnits"][string(&bar["id"])?], own),
            "the expanded bar uses a different font context"
        );
    }
    let declarations = writes(node, property)?;
    let explicit = if property == "caretHeight" {
        require!(
            declarations.len() == 2
                && declarations[0]["value"] == json!({"kind":"length","value":1,"unit":"lh"})
                && declarations.iter().all(|d| d.get("when").is_none()),
            "invalid caret height default or override"
        );
        declarations[1]
    } else {
        declaration(node, property)?
    };
    let original = &explicit["value"];
    let n = number(&original["value"])?;
    require!(
        form(original) == "length:dp"
            && n != 0.
            && (property != "caretHeight" || n > 0.)
            && without(root, property, "length:dp") == *tree(off),
        "wrong original or omission"
    );
    let mut list = vec![];
    for unit in forms(property) {
        let mut next = doc.clone();
        let basis = if UNITS.contains(&unit) {
            Some(number(&own[unit])?)
        } else {
            None
        };
        let amount = basis.map(|b| n / b);
        if let Some(b) = basis {
            require!(
                (n / b).is_finite()
                    && n / b != 0.
                    && (property != "caretHeight" || ((n / b * b) as f32) as f64 == n),
                "invalid metric rewrite"
            )
        }
        let value = match unit {
            "inherit" => {
                let (parent, _) = id.rsplit_once('.').ok_or("missing parent")?;
                style(node_mut(tree_mut(&mut next), parent)?)?.push(explicit.clone());
                json!({"kind":"keyword","value":"inherit"})
            }
            "token" => {
                next["tokens"] = json!([{"id":"host#sameValue","name":"sameValue","group":"other","value":original,"syntax":"theme","location":doc["components"][0]["location"]}]);
                json!({"kind":"token","token":"host#sameValue","resolved":original})
            }
            "clamp" => {
                let bound = json!({"unit":"px","value":n});
                json!({"kind":"clamp","min":bound,"preferred":bound,"max":bound})
            }
            _ => {
                let val = match unit {
                    "px" | "sp" => n,
                    "pt" => n * 0.75,
                    "rem" => n / number(&base["size"])?,
                    "em" => n / number(&own["size"])?,
                    "vw" | "svw" | "lvw" | "dvw" | "cqw" | "cqi" => n / v.w as f64 * 100.,
                    "vh" | "svh" | "lvh" | "dvh" | "cqh" | "cqb" => n / v.h as f64 * 100.,
                    "vmin" | "cqmin" => n / v.w.min(v.h) as f64 * 100.,
                    "vmax" | "cqmax" => n / v.w.max(v.h) as f64 * 100.,
                    _ => amount.ok_or("unknown length")?,
                };
                json!({"kind":"length","unit":unit,"value":val})
            }
        };
        let target = node_mut(tree_mut(&mut next), id)?;
        style(target)?
            .iter_mut()
            .find(|d| *d == explicit)
            .ok_or("missing override")?["value"] = value;
        let kind = label(unit);
        let stripped = without(tree(&next), property, &kind);
        require!(stripped != *tree(&next), "missing rewritten cell");
        let check = if unit == "inherit" {
            without(&stripped, property, "length:dp")
        } else {
            stripped.clone()
        };
        require!(check == *tree(off), "rewrite changed omission");
        let mut removed = next.clone();
        *tree_mut(&mut removed) = stripped;
        list.push(Variant {
            form: kind,
            doc: next,
            removed,
            basis,
            amount,
        })
    }
    Ok(list)
}
pub fn verify_negative(
    doc: &V,
    off: &V,
    p: &str,
    id: &str,
    r: &V,
    v: View,
    reason: &str,
) -> Result {
    require!(
        r["fontUnits"][id]["unavailable"] == reason,
        "wrong negative control"
    );
    require!(
        variants(doc, off, p, id, r, v)
            .is_err_and(|e| e.to_string() == "unverified face or glyphs"),
        "negative control accepted"
    );
    Ok(())
}
