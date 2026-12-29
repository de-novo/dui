//! JSON on one line, as JavaScript writes its values.
use dui_native_map::foundation::{fact::FactValue as F, number::js_text};

/// The value on one line, with `gap` after each comma and colon. JSON writes a number that is none
/// as `null`.
pub(crate) fn flat(value: &F, gap: &str) -> Result<String, String> {
    let comma = format!(",{gap}");
    let joined = |open, items: Vec<String>, close| format!("{open}{}{close}", items.join(&comma));
    Ok(match value {
        F::Number(number) if !number.value.is_finite() => "null".to_owned(),
        F::Number(number) => js_text(number.value),
        F::Null | F::Bool(_) | F::Text(_) => {
            serde_json::to_string(value).map_err(|error| error.to_string())?
        }
        F::List(items) => joined(
            '[',
            items
                .iter()
                .map(|item| flat(item, gap))
                .collect::<Result<_, _>>()?,
            ']',
        ),
        F::Record(fields) => {
            let field = |(key, value): &(String, F)| {
                Ok(format!("{}{gap}{}", name(key)?, flat(value, gap)?))
            };
            let fields = fields.iter().map(field).collect::<Result<_, String>>()?;
            joined('{', fields, '}')
        }
    })
}
pub(crate) fn name(key: &str) -> Result<String, String> {
    let key = serde_json::to_string(key).map_err(|error| error.to_string())?;
    Ok(format!("{key}:"))
}
