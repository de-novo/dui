//! Check recorded surrounding facts with the installed converter.
use super::compose::{dp, reason, style};
use super::*;
mod buttons;
mod defaults;
fn request(facts: V, around: V) -> V {
    json!(["convertCase",[{"platform":"Flutter","facts":facts,"around":around}]])
}
fn values(row: &V, on: &str, fields: &[&str]) -> V {
    V::Array(
        fields
            .iter()
            .map(|key| style(row, on, key).map_or(V::Null, |v| v["value"].clone()))
            .collect(),
    )
}
mod notches;
mod pictures;
mod scroll;
