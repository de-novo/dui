//! The resources of a small application by the reference that a layout writes, such as
//! `@drawable/card`: `{value, unit}`, and in `sides` what a drawable says of its view.
use super::{
    ANDROID, F, File, elements, text,
    values::{color, is_word, number},
};
use dui_native_map::android::resource_dimension;
use roxmltree::{Document, Node};

/// A length as `{value, unit}`, a color as its four bytes, a number or the text itself.
pub fn literal(raw: &str) -> F {
    let amount = || match raw.trim().strip_prefix("0x") {
        Some(digits) => u32::from_str_radix(digits, 16).ok().map(f64::from),
        None => raw.trim().parse().ok().filter(|v: &f64| v.is_finite()),
    };
    resource_dimension(raw)
        .or_else(|| color(raw))
        .or_else(|| amount().map(number))
        .unwrap_or_else(|| text(raw))
}

/// The text before the first element. Comments do not end it.
fn words(node: Node<'_, '_>) -> String {
    let before = node.children().take_while(|child| !child.is_element());
    before
        .filter(Node::is_text)
        .filter_map(|child| child.text())
        .collect()
}

/// What a drawable says of the view it is the background of, and not of its own picture.
fn is_optical(name: &str) -> bool {
    let side = name.strip_prefix("opticalInset");
    side.is_some_and(|side| ["Left", "Top", "Right", "Bottom"].contains(&side))
}

fn attributes(node: Node<'_, '_>) -> Vec<(String, F)> {
    let read = |one: roxmltree::Attribute<'_, '_>| {
        let name = match one.namespace() {
            None | Some(ANDROID) => one.name().to_owned(),
            Some(space) => format!("{{{space}}}{}", one.name()),
        };
        (name, literal(one.value()))
    };
    node.attributes().map(read).collect()
}

/// Sets a field. One that is there already keeps its place.
fn set(fields: &mut Vec<(String, F)>, name: &str, value: F) {
    match fields.iter_mut().find(|(own, _)| own == name) {
        Some((_, own)) => *own = value,
        None => fields.push((name.to_owned(), value)),
    }
}

/// A drawable file in the form that dui-native-map/src/android/drawable converts.
fn drawable(node: Node<'_, '_>, file: &str) -> Option<F> {
    let (own, sides): (Vec<_>, Vec<_>) = attributes(node)
        .into_iter()
        .partition(|(name, _)| !is_optical(name));
    let value = match node.tag_name().name() {
        "vector" => F::object([("drawable", text("image")), ("path", text(file))]),
        "shape" => {
            let mut fields = Vec::new();
            set(&mut fields, "drawable", text("shape"));
            set(&mut fields, "shape", text("rectangle"));
            for (name, value) in own {
                set(&mut fields, &name, value);
            }
            for part in elements(node) {
                let given = F::Record(attributes(part));
                match part.tag_name().name() {
                    "solid" => {
                        if let Some(color) = given.field("color") {
                            set(&mut fields, "solid", color.clone());
                        }
                    }
                    name => set(&mut fields, name, given),
                }
            }
            F::Record(fields)
        }
        _ => return None,
    };
    let mut found = vec![("value".to_owned(), value)];
    if !sides.is_empty() {
        found.push(("sides".to_owned(), F::Record(sides)));
    }
    Some(F::Record(found))
}

/// `<color name="x">#fff</color>` and `<array name="x"><item>…</item></array>`.
fn value(node: Node<'_, '_>) -> F {
    let items: Vec<_> = elements(node).map(|item| literal(&words(item))).collect();
    if !items.is_empty() {
        return F::object([("value", F::List(items))]);
    }
    let value = literal(&words(node));
    match value.field("unit") {
        Some(_) => value,
        None => F::object([("value", value)]),
    }
}

/// The files are those of the folder `res`, by their paths in it.
pub fn read(files: &[File]) -> Result<F, String> {
    let mut files: Vec<_> = files.iter().collect();
    files.sort_by_key(|one| one.file.split('/').collect::<Vec<_>>());
    let mut found = Vec::new();
    for File { file, text } in files {
        let Some((folder @ ("values" | "drawable"), name)) = file.split_once('/') else {
            continue;
        };
        let document = Document::parse(text).map_err(|error| format!("{file}: {error}"))?;
        let root = document.root_element();
        if folder == "drawable" {
            let name = name.trim_end_matches(".xml");
            if let Some(value) = drawable(root, file).filter(|_| is_word(name)) {
                set(&mut found, &format!("@drawable/{name}"), value);
            }
            continue;
        }
        for one in elements(root) {
            let tag = one.tag_name().name();
            let kind = if tag.ends_with("array") { "array" } else { tag };
            let name = one.attribute("name").filter(|name| is_word(name));
            if let (Some(name), "array" | "color" | "dimen" | "drawable") = (name, kind) {
                set(&mut found, &format!("@{kind}/{name}"), value(one));
            }
        }
    }
    Ok(F::Record(found))
}
