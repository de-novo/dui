//! Motion facts through the whole converter. The recorded rows are what the converter gave
//! before it was native; the other cases keep its boundaries, order and reasons.
use super::value::truth;
use super::*;
use std::cell::RefCell;

mod assembly;
mod inputs;
mod preparation;
mod recorded;
mod sampling;
mod solvers;
mod trajectories;

fn json(text: &str) -> F {
    serde_json::from_str(text).expect("a JSON value")
}
fn fact(value: serde_json::Value) -> F {
    json(&value.to_string())
}
fn text(value: &str) -> F {
    F::Text(value.to_owned())
}
/// What stands for a function or a cycle of the source.
fn handle(slot: f64) -> F {
    rec! {HANDLE => slot}
}
fn numbers(row: &F) -> Vec<f64> {
    row.items().iter().filter_map(F::number).collect()
}
fn offsets(frames: &F) -> Vec<f64> {
    let offsets = frames.items().iter().map(|frame| frame.at("offset"));
    offsets.filter_map(F::number).collect()
}

/// The style conversion of the caller, for the few inputs that the cases write.
#[derive(Default)]
struct Styles {
    styles: Vec<F>,
    writes: Vec<F>,
    asked: RefCell<Vec<String>>,
}
impl Host for Styles {
    fn convert(&self, fact: &F) -> Read<F> {
        let input = fact.string("path").unwrap_or_default();
        self.asked.borrow_mut().push(input.to_owned());
        let asked = without(fact, &["from"]);
        let known = self
            .styles
            .iter()
            .find(|row| agrees(&row.items()[0], &asked, 0.));
        if let Some(row) = known {
            return Ok(row.items()[1].clone());
        }
        assert!(self.styles.is_empty(), "no recorded style: {asked:?}");
        let value = fact.at("value").number().ok_or("Not a number")?;
        let (property, value) = match input {
            "alpha" | "opacity" => ("opacity", value::count(value)),
            "widgets.Positioned.top" => ("top", value::length(value, "px")),
            _ => return Err(format!("No style of the case: {input}")),
        };
        let style = rec! {"property" => property, "value" => value};
        Ok(rec! {"style" => [style], "unresolvedStyle" => Vec::<F>::new()})
    }
    fn writes(&self, platform: &str, input: &str) -> Read<Vec<String>> {
        let name = format!("{platform}/{input}");
        let rows = self.writes.iter().map(F::items);
        let known = rows.filter(|row| row[0].text() == Some(&name));
        let names = known.flat_map(|row| row[1].items());
        Ok(names.filter_map(F::text).map(str::to_owned).collect())
    }
}
fn around(host: &dyn Host) -> Cx<'_> {
    Cx {
        host,
        math: Math::default(),
        segments: Segments::read,
        origin: F::List(vec![F::numeric(0.5); 2]),
        own_transform: false,
        rtl: false,
    }
}
fn converted(target: &str, facts: &[F]) -> F {
    native_motion(&around(&Styles::default()), target, facts)
}
pub(super) fn with_cx<T>(run: impl FnOnce(&Cx) -> T) -> T {
    run(&around(&Styles::default()))
}
fn refused<T: std::fmt::Debug>(result: Read<T>, words: &str) {
    let reason = result.expect_err(words);
    assert!(reason.contains(words), "{reason:?} has no {words:?}");
}

/// Equal values, whose numbers may differ by the last digits of another math library.
fn agrees(a: &F, b: &F, share: f64) -> bool {
    match (a, b) {
        (F::Number(a), F::Number(b)) => {
            let (a, b) = (a.value, b.value);
            a == b || (a - b).abs() <= share * a.abs().max(b.abs()).max(1e-6)
        }
        (F::List(a), F::List(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| agrees(a, b, share))
        }
        (F::Record(a), F::Record(b)) => {
            let found = |key: &str| b.iter().find(|(name, _)| name == key);
            a.len() == b.len()
                && a.iter()
                    .all(|(key, a)| found(key).is_some_and(|(_, b)| agrees(a, b, share)))
        }
        _ => a == b,
    }
}
