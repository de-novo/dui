//! Preserve declaration order, including the contiguous numbered colors
//! of measured palettes. The host checks uniqueness when indexing the rows.
use super::*;

fn row(out: &mut Vec<F>, platform: &str, name: &str, entry: F) {
    out.push(F::List(vec![text(&format!("{platform}/{name}")), entry]));
}
fn declarations(out: &mut Vec<F>, platform: &str, group: &F) -> Option<()> {
    for case in group.at("cases").items() {
        for name in case.at("names").items() {
            row(
                out,
                platform,
                &format!("{}.{}", case.string("type")?, name.text()?),
                F::object([("constant", name.clone())]),
            );
        }
    }
    for constants in group.at("constants").items() {
        let mut define = |name: &str, v: &F| {
            let mut entry = F::object([("constant", v.clone())]);
            for k in ["unit", "type"] {
                entry.assign(k, constants.field(k));
            }
            row(out, platform, name, entry);
        };
        for (name, v) in constants.at("values").pairs() {
            define(name, v);
        }
        for name in constants.at("inputs").items() {
            define(name.text()?, &F::Null);
        }
    }
    for maker in group.at("makers").items() {
        let mut options = maker.clone();
        omit(&mut options, &["make", "inputs", "args", "given", "each"]);
        let mut entry = F::object([("make", maker.field("make")?.clone())]);
        entry.assign("args", maker.field("args"));
        entry.assign("given", maker.field("given"));
        entry.put("options", options);
        for name in maker.at("inputs").items() {
            row(out, platform, name.text()?, entry.clone());
        }
        for (name, fields) in maker.at("each").pairs() {
            let mut given = F::object([]);
            merge(&mut given, maker.at("given"));
            merge(&mut given, fields);
            entry.put("given", given);
            row(out, platform, name, entry.clone());
        }
    }
    for (name, other) in group.at("same").pairs() {
        row(out, platform, name, F::object([("same", other.clone())]));
    }
    Some(())
}
fn palette(path: &str) -> Option<&str> {
    let (base, index) = path.strip_suffix(']')?.rsplit_once('[')?;
    (!index.is_empty() && index.bytes().all(|c| c.is_ascii_digit())).then_some(base)
}
fn observations(out: &mut Vec<F>, platform: &str, data: &F) {
    let mut lists: Vec<(&str, Vec<F>)> = vec![];
    for (path, variants) in data.at("colors").pairs() {
        let follows = data.at("accentDependent").items().contains(&text(path));
        let entry = F::object([
            ("variants", variants.clone()),
            ("follows", F::Bool(follows)),
        ]);
        if let Some(base) = palette(path) {
            if let Some((_, items)) = lists.iter_mut().find(|(name, _)| *name == base) {
                items.push(entry);
            } else {
                lists.push((base, vec![entry]));
            }
        } else {
            row(out, platform, path, entry);
        }
    }
    for (path, items) in lists {
        row(out, platform, path, F::object([("list", F::List(items))]));
    }
    for (path, v) in data.at("numbers").pairs() {
        if v.number().is_some_and(|x| x > 1e-6 && x < 1e6) {
            row(
                out,
                platform,
                path,
                F::object([("constant", v.clone()), ("unit", text("dp"))]),
            );
        }
    }
}
pub(super) fn entries() -> Option<F> {
    let data: F = serde_json::from_str(include_str!(
        "../../../../rules/input/native-values/apple.v1.json"
    ))
    .ok()?;
    let mut out = vec![];
    for group in data.at("platforms").items() {
        for platform in group.at("platforms").items() {
            declarations(&mut out, platform.text()?, group)?;
        }
    }
    for (platform, data) in measured()?.pairs() {
        observations(&mut out, platform, data);
    }
    Some(F::List(out))
}
