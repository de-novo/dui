//! The recorded form of a table: JSON with two spaces, and numbers as JavaScript writes them.
use dui_native_map::foundation::{fact::FactValue as F, number::js_text};

fn line(out: &mut String, depth: usize) {
    out.push('\n');
    out.extend(std::iter::repeat_n("  ", depth));
}
fn write(out: &mut String, value: &F, depth: usize) -> Result<(), String> {
    match value {
        F::Number(number) if !number.value.is_finite() => {
            return Err(format!(
                "a number of the table is {}",
                js_text(number.value)
            ));
        }
        F::Number(number) => out.push_str(&js_text(number.value)),
        F::Null | F::Bool(_) | F::Text(_) => {
            out.push_str(&serde_json::to_string(value).map_err(|error| error.to_string())?);
        }
        F::List(items) if items.is_empty() => out.push_str("[]"),
        F::Record(fields) if fields.is_empty() => out.push_str("{}"),
        F::List(items) => {
            for (at, item) in items.iter().enumerate() {
                out.push(if at == 0 { '[' } else { ',' });
                line(out, depth + 1);
                write(out, item, depth + 1).map_err(|error| format!("[{at}] {error}"))?;
            }
            line(out, depth);
            out.push(']');
        }
        F::Record(fields) => {
            for (at, (key, item)) in fields.iter().enumerate() {
                out.push(if at == 0 { '{' } else { ',' });
                line(out, depth + 1);
                out.push_str(&serde_json::to_string(key).map_err(|error| error.to_string())?);
                out.push_str(": ");
                write(out, item, depth + 1).map_err(|error| format!("{key} {error}"))?;
            }
            line(out, depth);
            out.push('}');
        }
    }
    Ok(())
}
pub(crate) fn json(table: &F) -> Result<String, String> {
    let mut out = String::new();
    write(&mut out, table, 0)?;
    out.push('\n');
    Ok(out)
}

#[test]
fn a_table_is_written_as_it_is_recorded() {
    use crate::native::{arr, obj};
    let table = obj! { b: [1.5, -0.], a: obj! {}, c: arr![], d: "\"é" };
    assert_eq!(
        json(&table).as_deref(),
        Ok(
            "{\n  \"b\": [\n    1.5,\n    0\n  ],\n  \"a\": {},\n  \"c\": [],\n  \"d\": \"\\\"é\"\n}\n"
        )
    );
    let wrong = json(&obj! { a: [obj! { width: f64::NAN }] });
    assert_eq!(
        wrong,
        Err("a [0] width a number of the table is NaN".to_owned())
    );
}
