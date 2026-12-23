//! The conditions under which a part of a control shows or takes another style.
use super::draw::{Scene, Slots};
use super::value::Context;
use crate::source_model::{ColorScheme, ControlState};

impl Scene<'_> {
    pub(super) fn holds(&self, conditions: &[String], slots: &Slots) -> Result<bool, String> {
        for condition in conditions {
            let (wanted, condition) = match condition.strip_prefix('!') {
                Some(condition) => (false, condition),
                None => (true, condition.as_str()),
            };
            if self.condition(condition, slots)? != wanted {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub(super) fn condition(&self, condition: &str, slots: &Slots) -> Result<bool, String> {
        let one_of = |value: &Option<String>, names: &str| {
            value
                .as_deref()
                .is_some_and(|value| names.split('|').any(|name| name == value))
        };
        let item = |test: &dyn Fn(usize, usize) -> bool| {
            self.item.is_some_and(|(index, count)| test(index, count))
        };
        Ok(match condition.split_once(':') {
            Some(("variant", names)) => one_of(&self.control.variant, names),
            Some(("size", names)) => one_of(&self.control.size, names),
            Some(("slot", names)) => names
                .split('|')
                .any(|name| slots.present.contains_key(name)),
            // `more:actions=2`: the slot holds more nodes than this.
            Some(("more", test)) => {
                let (name, most) = test
                    .split_once('=')
                    .and_then(|(name, most)| Some((name, most.parse::<usize>().ok()?)))
                    .ok_or_else(|| format!("bad condition {condition}"))?;
                slots.present.get(name).is_some_and(|count| *count > most)
            }
            // The app states the number, so a default of the look does not count.
            Some(("has", name)) => self.control.numbers.contains_key(name),
            Some(("scheme", "dark")) => self.scheme == ColorScheme::Dark,
            // The value lies above a fraction of the range.
            Some(("above", fraction)) => {
                let fraction: f64 = fraction
                    .parse()
                    .map_err(|_| format!("bad condition {condition}"))?;
                self.number("value").is_ok_and(|value| value > fraction)
            }
            // `below:value=warning`: one number of the control is less than another.
            Some(("below", test)) => {
                let (name, other) = test
                    .split_once('=')
                    .ok_or_else(|| format!("bad condition {condition}"))?;
                self.raw(name)
                    .zip(self.raw(other))
                    .is_some_and(|(value, other)| value < other)
            }
            // `reaches:level=0.5`: the number covers this share of the repetition.
            Some(("reaches", test)) => {
                let (name, share) = test
                    .split_once('=')
                    .and_then(|(name, share)| Some((name, share.parse::<f64>().ok()?)))
                    .ok_or_else(|| format!("bad condition {condition}"))?;
                let number = self.number(name)?;
                item(&|index, _| number >= index as f64 + share)
            }
            // `before:first`, `after:last`: the repetition lies before or after the one that a
            // number of the control names.
            Some(("before", name)) => {
                let edge = self.number(name).ok();
                item(&|index, _| edge.is_some_and(|edge| (index as f64) < edge))
            }
            Some(("after", name)) => {
                let edge = self.number(name).ok();
                item(&|index, _| edge.is_some_and(|edge| index as f64 > edge))
            }
            // `column:first/7=0`: the repetitions fill rows of 7, the first one from the column
            // that a number of the control names, and this one is in column 0.
            Some(("column", test)) => {
                let (from, columns, wanted) = test
                    .split_once('=')
                    .and_then(|(row, wanted)| Some((row.split_once('/')?, wanted.parse().ok()?)))
                    .and_then(|((from, columns), wanted): (_, usize)| {
                        Some((from, columns.parse::<usize>().ok()?, wanted))
                    })
                    .filter(|(_, columns, _)| *columns > 0)
                    .ok_or_else(|| format!("bad condition {condition}"))?;
                let from = self.number(from)? as usize;
                item(&|index, _| (index + from) % columns == wanted)
            }
            // The node of a repeated slot, or the one before it, is a selected control.
            Some(("item", "selected")) => {
                item(&|index, _| self.selected.get(index).is_some_and(|one| *one))
            }
            Some(("previous", "selected")) => item(&|index, _| {
                let previous = index.checked_sub(1);
                previous
                    .and_then(|at| self.selected.get(at))
                    .is_some_and(|one| *one)
            }),
            Some(("next", "selected")) => {
                item(&|index, _| self.selected.get(index + 1).is_some_and(|one| *one))
            }
            // Every second repetition, and a slot that holds an odd number of nodes.
            None if condition == "odd" => item(&|index, _| index % 2 == 1),
            Some(("odd", slot)) => {
                let count = slots.present.get(slot);
                count.is_some_and(|count| count % 2 == 1)
            }
            // `is:hour=7`: a number of the control has this value.
            Some(("is", test)) => {
                let (name, wanted) = test
                    .split_once('=')
                    .and_then(|(name, wanted)| Some((name, wanted.parse::<f64>().ok()?)))
                    .ok_or_else(|| format!("bad condition {condition}"))?;
                self.number(name).is_ok_and(|value| value == wanted)
            }
            None if condition == "first" => item(&|index, _| index == 0),
            None if condition == "last" => item(&|index, count| index + 1 == count),
            // The repetition the control's `index` names, and those below its `value`.
            None if condition == "current" => {
                let current = self.number("index").ok();
                item(&|index, _| current == Some(index as f64))
            }
            None if condition == "filled" => {
                let value = self.control.numbers.get("value").copied().unwrap_or(0.0);
                item(&|index, _| (index as f64) < value)
            }
            None => match ControlState::named(condition) {
                Some(state) => self.control.state.contains(&state),
                None => return Err(format!("unknown condition {condition}")),
            },
            Some(_) => return Err(format!("unknown condition {condition}")),
        })
    }
}
