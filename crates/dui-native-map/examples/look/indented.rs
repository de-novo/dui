//! The recorded form of measurements: JSON as JavaScript indents it.
use super::flat::{flat, name};
use dui_native_map::foundation::fact::FactValue as F;

/// JSON with a line for each value, indented by `step` spaces. `apart` picks the records that stand
/// on one line with a space at both ends.
pub(crate) fn json(value: &F, step: usize, apart: impl Fn(&F) -> bool) -> Result<String, String> {
    fn write(
        out: &mut String,
        value: &F,
        [step, depth]: [usize; 2],
        apart: &dyn Fn(&F) -> bool,
    ) -> Result<(), String> {
        let items: Vec<_> = match value {
            F::List(items) => items.iter().map(|item| (String::new(), item)).collect(),
            F::Record(fields) => fields
                .iter()
                .map(|(key, value)| Ok((name(key)? + " ", value)))
                .collect::<Result<_, String>>()?,
            F::Null | F::Bool(_) | F::Number(_) | F::Text(_) => Vec::new(),
        };
        let line = flat(value, "")?;
        if items.is_empty() {
            out.push_str(&line);
            return Ok(());
        }
        let gap = |depth| match apart(value) {
            true => " ".to_owned(),
            false => format!("\n{}", " ".repeat(step * depth)),
        };
        out.push_str(&line[..1]);
        for (at, (name, item)) in items.into_iter().enumerate() {
            out.push_str(if at == 0 { "" } else { "," });
            out.push_str(&gap(depth + 1));
            out.push_str(&name);
            write(out, item, [step, depth + 1], apart)?;
        }
        out.push_str(&gap(depth));
        out.push_str(&line[line.len() - 1..]);
        Ok(())
    }
    let mut out = String::new();
    write(&mut out, value, [step, 0], &apart)?;
    Ok(out)
}

pub(crate) fn without(record: &F, names: &[&str]) -> F {
    let kept = record.pairs().iter();
    let kept = kept.filter(|(name, _)| !names.contains(&name.as_str()));
    F::Record(kept.cloned().collect())
}
/// A document with one case per line, so a change shows as the lines of the cases it touches.
pub(crate) fn document(document: &F) -> Result<String, String> {
    let line = |(id, one): &(String, F)| Ok(format!("    {} {}", name(id)?, flat(one, "")?));
    let cases = document.at("cases").pairs().iter().map(line);
    let cases = cases.collect::<Result<Vec<_>, String>>()?.join(",\n");
    let head = json(&without(document, &["cases"]), 2, |_| false)?;
    let head = head.trim_end_matches("\n}");
    Ok(format!("{head},\n  \"cases\": {{\n{cases}\n  }}\n}}\n"))
}
