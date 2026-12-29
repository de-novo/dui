//! Password text is counted in Unicode scalar values, including any
//! supplementary characters. A reveal timeout affects only the last one.
use super::{F, arguments};

fn sign(v: &F) -> Option<String> {
    if let Some(n) = v.number().filter(|n| *n > 0. && n.fract() == 0.) {
        return char::from_u32(n as u32).map(|c| c.to_string());
    }
    v.text()
        .filter(|s| s.chars().count() == 1)
        .map(String::from)
}

pub fn hide(text: &str, mask: &str, last: bool) -> String {
    let mut chars = text.chars();
    let end = last.then(|| chars.next_back()).flatten();
    let mut result = mask.repeat(chars.count());
    if let Some(c) = end {
        result.push(c)
    }
    result
}

pub fn revealed(text: &[F], mask: &str) -> Option<String> {
    let letters = text.iter().map(F::text).collect::<Option<String>>()?;
    Some(hide(&letters, mask, true))
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Masked,
    Sign,
    LastShows,
}

impl Action {
    pub fn read(&self, v: &F) -> Option<F> {
        let rule = v.at("rule");
        let given = v.at("given");
        let value = v.at("value");
        let by = rule.string("by").and_then(|k| given.field(k));
        match self {
            Self::Sign => {
                let value = sign(value).filter(|s| s != "\"")?;
                Some(F::object([(
                    "style",
                    F::List(vec![
                        F::Text("textMask".into()),
                        F::Text(format!("\"{value}\"")),
                    ]),
                )]))
            }
            Self::Masked => {
                let text = value.text()?;
                let shown = if let Some(open) = rule.field("open")
                    && arguments::holds(&F::object([("when", open.clone())]), given)
                {
                    text.into()
                } else {
                    let mask = if let Some(v) = by {
                        sign(v)?
                    } else {
                        rule.string("masked")?.to_owned()
                    };
                    let last = v.string("lastShows");
                    hide(text, last.unwrap_or(&mask), last.is_some())
                };
                Some(F::object([("child", F::Text(shown))]))
            }
            Self::LastShows => {
                let within = rule.at("within");
                let limit = if let Some(key) = within.text() {
                    given
                        .field(key)
                        .filter(|v| **v != F::Null)
                        .map_or(Some(0.), F::number)?
                } else {
                    within.number()?
                };
                if value.number()? >= limit {
                    return Some(F::object([]));
                }
                let mask = by
                    .and_then(sign)
                    .map(F::Text)
                    .unwrap_or_else(|| rule.at("lastShows").clone());
                Some(F::object([("lastShows", mask)]))
            }
        }
    }
}
