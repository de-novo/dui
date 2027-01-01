//! The records of what the Flutter host measures: the case facts without what a reader can tell
//! from the rest, and their JSON text. Fields keep the order in which the host wrote them.
use dui_native_map::foundation::{fact::FactValue as F, number::js_text};

pub type Fields = Vec<(String, F)>;

/// JSON as `JSON.stringify` writes it: in one line, or with two spaces for each level from
/// `depth` on.
fn write(out: &mut String, value: &F, depth: Option<usize>) {
    let line = |out: &mut String, depth: Option<usize>| {
        if let Some(depth) = depth {
            out.push('\n');
            out.extend(std::iter::repeat_n("  ", depth));
        }
    };
    let deeper = depth.map(|depth| depth + 1);
    match value {
        F::Null => out.push_str("null"),
        F::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
        F::Number(number) => out.push_str(&js_text(number.value)),
        F::Text(text) => quote(out, text),
        F::List(items) => {
            out.push('[');
            for (at, item) in items.iter().enumerate() {
                out.push_str(if at == 0 { "" } else { "," });
                line(out, deeper);
                write(out, item, deeper);
            }
            line(out, depth.filter(|_| !items.is_empty()));
            out.push(']');
        }
        F::Record(fields) => {
            out.push('{');
            for (at, (key, item)) in fields.iter().enumerate() {
                out.push_str(if at == 0 { "" } else { "," });
                line(out, deeper);
                quote(out, key);
                out.push_str(if depth.is_some() { ": " } else { ":" });
                write(out, item, deeper);
            }
            line(out, depth.filter(|_| !fields.is_empty()));
            out.push('}');
        }
    }
}

fn quote(out: &mut String, text: &str) {
    out.push_str(&serde_json::Value::from(text).to_string());
}

/// The value in one line.
pub fn line(value: &F) -> String {
    let mut out = String::new();
    write(&mut out, value, None);
    out
}

/// A record in lines, with one line for each case, so that a change shows as the lines of the
/// cases it touches. `rows` are those lines, in the brackets `open` and `close`.
pub fn lines(head: Fields, name: &str, [open, close]: [&str; 2], rows: &[String]) -> String {
    let mut out = String::new();
    write(&mut out, &F::Record(head), Some(0));
    out.truncate(out.trim_end_matches("\n}").len());
    let rows: Vec<_> = rows.iter().map(|row| format!("    {row}")).collect();
    out.push_str(&format!(",\n  \"{name}\": {open}\n"));
    out.push_str(&rows.join(",\n"));
    out.push_str(&format!("\n  {close}\n}}\n"));
    out
}

/// The text of a record of controls or styles.
pub fn text(mut head: Fields) -> String {
    let cases = taken(&mut head, "cases");
    let row = |(id, case): &(String, F)| {
        let mut row = String::new();
        quote(&mut row, id);
        format!("{row}: {}", line(case))
    };
    let rows: Vec<_> = cases.iter().flat_map(F::pairs).map(row).collect();
    lines(head, "cases", ["{", "}"], &rows)
}

pub fn taken(fields: &mut Fields, name: &str) -> Option<F> {
    let at = fields.iter().position(|(key, _)| key == name)?;
    Some(fields.remove(at).1)
}

/// Sets a field where it stands, or after the others.
pub fn put(fields: &mut Fields, name: &str, value: F) {
    match fields.iter_mut().find(|(key, _)| key == name) {
        Some((_, old)) => *old = value,
        None => fields.push((name.to_owned(), value)),
    }
}

/// Leaves out pictures, frames without a size and records without a field.
fn pruned(fields: &[(String, F)]) -> F {
    let none = |value: &F, side| value.field(side).and_then(F::number) == Some(0.0);
    let kept = fields.iter().filter(|(key, value)| {
        !key.starts_with("picture@")
            && !(none(value, "width") && none(value, "height"))
            && !matches!(value, F::Record(fields) if fields.is_empty())
    });
    let deep = |(key, value): &(String, F)| {
        let value = if let F::Record(fields) = value {
            pruned(fields)
        } else {
            value.clone()
        };
        (key.clone(), value)
    };
    F::Record(kept.map(deep).collect())
}

/// The cases as they are recorded. The ink of a scene is left out where it is that of the light one.
pub fn compact(cases: &F) -> Result<Fields, String> {
    let mut all = Fields::new();
    for (id, case) in cases.pairs() {
        let mut rest = case.pairs().to_vec();
        let scenes = taken(&mut rest, "scenes").unwrap_or(F::Null);
        let light = scenes.field("light");
        let ink = |scene: &F| scene.field("ink").map(line);
        let light = ink(light.ok_or_else(|| format!("{id}: no light scene"))?);
        let mut kept = Fields::new();
        for (name, scene) in scenes.pairs() {
            let mut other = scene.pairs().to_vec();
            let own = taken(&mut other, "ink");
            // The light scene stays in the record, also without a field: it says that it was drawn.
            let stays = name == "light" || ink(scene) != light;
            if let Some(own) = own.filter(|_| stays) {
                other.insert(0, ("ink".to_owned(), own));
            }
            let scene = pruned(&other);
            if stays || !scene.pairs().is_empty() {
                kept.push((name.clone(), pruned(scene.pairs())));
            }
        }
        let mut case = pruned(&rest).pairs().to_vec();
        case.push(("scenes".to_owned(), F::Record(kept)));
        put(&mut all, id, F::Record(case));
    }
    Ok(all)
}

/// What a run draws: every case, or those of some kinds or of one look.
#[derive(Default)]
pub struct Part {
    pub kinds: Option<Vec<String>>,
    pub look: Option<&'static str>,
}

impl Part {
    /// The recorded cases, with those that the run drew in their place.
    pub fn merged(&self, recorded: &F, drawn: Fields) -> Fields {
        if self.kinds.is_none() && self.look.is_none() {
            return drawn;
        }
        let says = |case: &F, name| case.field(name).and_then(F::text).map(str::to_owned);
        let mut all = (recorded.field("cases").unwrap_or(&F::Null))
            .pairs()
            .to_vec();
        all.retain(|(id, case)| {
            let (kind, look) = (says(case, "kind"), says(case, "look"));
            drawn.iter().any(|(key, _)| key == id)
                || (self.kinds.as_ref())
                    .is_some_and(|kinds| kind.is_none_or(|kind| !kinds.contains(&kind)))
                || (self.look).is_some_and(|wanted| look.as_deref() != Some(wanted))
        });
        for (id, case) in drawn {
            put(&mut all, &id, case);
        }
        all
    }
}

/// The record of the facts that the host wrote. `named` are the groups of colors in it.
pub fn document(source: &str, facts: &F, named: &[&str], cases: Fields) -> Result<Fields, String> {
    let fact = |name: &str| facts.field(name).ok_or(format!("the host wrote no {name}"));
    let mut colors = Fields::new();
    for group in named {
        for (name, color) in (fact(group)?).pairs() {
            put(&mut colors, name, color.clone());
        }
    }
    let head = [
        ("schemaVersion", F::numeric(1.0)),
        ("source", F::Text(source.to_owned())),
        ("system", fact("system")?.clone()),
        ("colors", F::Record(colors)),
        ("cases", F::Record(cases)),
    ];
    Ok(head.map(|(key, value)| (key.to_owned(), value)).into())
}
