//! The recorded form of a table that keeps short values together: JSON in which every value that
//! fits on a line of 120 characters stands on one.
use super::flat::{flat, name};
use dui_native_map::foundation::fact::FactValue as F;

const WIDTH: usize = 120;

/// Characters are counted as JavaScript does, in units of UTF-16.
fn long(text: &str) -> usize {
    text.encode_utf16().count()
}
/// `room` is what the line has left for the value, with the comma behind it.
fn write(out: &mut String, value: &F, indent: &str, room: usize) -> Result<(), String> {
    let line = flat(value, " ")?;
    let fits = long(indent) + long(&line) <= room;
    let items: Vec<_> = match value {
        F::List(items) => items.iter().map(|item| (String::new(), item)).collect(),
        F::Record(fields) => fields
            .iter()
            .map(|(key, value)| Ok((name(key)? + " ", value)))
            .collect::<Result<_, String>>()?,
        F::Null | F::Bool(_) | F::Number(_) | F::Text(_) => Vec::new(),
    };
    if fits || !matches!(value, F::List(_) | F::Record(_)) {
        out.push_str(&line);
        return Ok(());
    }
    let inner = format!("{indent}  ");
    // An empty value that is too far to the right has an empty line of its own.
    out.push_str(&line[..1]);
    if items.is_empty() {
        out.push('\n');
    }
    for (at, (name, item)) in items.into_iter().enumerate() {
        out.push_str(if at == 0 { "\n" } else { ",\n" });
        out.push_str(&inner);
        out.push_str(&name);
        write(out, item, &inner, room.saturating_sub(1 + long(&name)))?;
    }
    out.push('\n');
    out.push_str(indent);
    out.push_str(&line[line.len() - 1..]);
    Ok(())
}
pub(crate) fn json(table: &F) -> Result<String, String> {
    let mut out = String::new();
    write(&mut out, table, "", WIDTH)?;
    Ok(out)
}
#[test]
fn a_value_stands_on_one_line_where_it_fits() {
    let text = |length| F::Text("x".repeat(length));
    let short = F::object([
        ("a", F::List(vec![F::numeric(1.5), F::numeric(-0.)])),
        ("b", F::object([])),
        ("c", F::numeric(f64::NAN)),
    ]);
    assert_eq!(
        json(&short).as_deref(),
        Ok("{\"a\": [1.5, 0], \"b\": {}, \"c\": null}")
    );
    let far = json(&F::List(vec![F::object([]), text(130)])).expect("a table");
    assert!(far.starts_with("[\n  {},\n"), "{far}");
    let deep = (0..60).fold(F::List(Vec::new()), |inner, _| F::List(vec![inner]));
    let deep = json(&deep).expect("a table");
    assert!(
        deep.contains(&format!("[\n\n{}]", " ".repeat(120))),
        "{deep}"
    );
    // `  "k": ["` and `"],` take 12 of the 120 characters.
    for (length, lines) in [(108, 4), (109, 6)] {
        let wide = F::object([("k", F::List(vec![text(length)])), ("long", text(130))]);
        let made = json(&wide).expect("a table");
        assert_eq!(made.lines().count(), lines, "{made}");
    }
}
