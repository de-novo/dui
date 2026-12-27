//! Text parts keep the measured family name and link paint at the host.
//! The selection, declaration kinds and target parts are determined here.
use super::{writes::*, *};

pub(super) fn links(v: &F) -> Option<F> {
    let count = read(Kind::Links, v)?.number()? as usize;
    let mut facts = vec![];
    for i in 1..=count {
        let part = format!("link-{i}");
        facts.push(on(model("textDecorationLine", keyword("underline")), &part));
        facts.push(on(observed(v.string("gives")?, i - 1), &part));
    }
    Some(F::List(facts))
}

// Repeated declarations on one file replace that field without changing
// its position in the tie break. A collection index belongs to that file.
pub(super) fn face(v: &F) -> Option<F> {
    let mut files = obj([]);
    for field in v.at("fields").items() {
        let key = field.string("on")?;
        let mut file = files.at(key).clone();
        if !file.is_object() {
            file = obj([]);
        }
        let name = simple(field.string("path")?);
        file.assign(name, field.field("value"));
        files.put(key, file);
    }
    let choices = files
        .pairs()
        .iter()
        .map(|(_, file)| {
            obj([
                ("present", F::Bool(file.has("font"))),
                (
                    "weight",
                    file.field("fontWeight").cloned().unwrap_or_else(|| n(400.)),
                ),
                (
                    "italic",
                    F::Bool(file.string("fontStyle") == Some("italic")),
                ),
            ])
        })
        .collect();
    let mut input = obj([
        ("files", F::List(choices)),
        ("style", v.at("style").clone()),
    ]);
    input.assign("weight", v.field("weight"));
    let choice = font(&input)?;
    if choice.has("error") {
        return Some(choice);
    }
    let file = &files.pairs().get(choice.number()? as usize)?.1;
    let mut face = file.string("font")?.to_owned();
    if let Some(index) = file.string("ttcIndex") {
        face.push('#');
        face.push_str(index);
    }
    let mut fact = observed(v.string("gives")?, 0);
    fact.put("face", text(face));
    fact.put("clearOn", F::Bool(true));
    Some(one(fact))
}

pub(super) fn cursor(v: &F) -> Option<F> {
    let check = read(Kind::Cursor, v)?;
    if check.has("error") {
        return Some(check);
    }
    // If the array is not a byte color the original converter leaves the
    // color value absent. No other color or drawable can stand in for it.
    let ink = color(v.at("channels")).unwrap_or_else(|| obj([("kind", text("color"))]));
    let mut facts = vec![model("caretColor", ink)];
    if let Some(width) = v.field("width") {
        let x = if let Some(x) = width.number() {
            n(round(x))
        } else {
            text(allowed(width.text()?, &["NaN", "Infinity", "-Infinity"])?)
        };
        let mut value = typed("length", x);
        value.assign("unit", v.field("unit"));
        facts.push(model("caretWidth", value));
    }
    Some(F::List(facts))
}

pub(super) fn language_line(v: &F) -> Option<F> {
    let values = language(v)?;
    Some(F::List(
        values
            .pairs()
            .iter()
            .map(|(key, x)| model(key, typed("number", x.clone())))
            .collect(),
    ))
}
