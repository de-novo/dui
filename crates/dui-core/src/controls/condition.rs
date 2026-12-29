//! The conditions under which a part of a control shows or takes another style. Some ask about
//! the control, the others where the repetition being drawn stands.
use super::draw::{Scene, Slots};
use super::repetition::Repetition;
use super::value::{Context, color, property, rounded};
use crate::source_model::{ColorScheme, ControlState, StyleProperty as P, StyleValue as V};
use std::str::FromStr;

/// The two sides of a test such as `hour=7`.
fn sides<T: FromStr>(test: &str) -> Result<(&str, T), String> {
    test.split_once('=')
        .and_then(|(name, wanted)| Some((name, wanted.parse().ok()?)))
        .ok_or_else(|| format!("bad condition {test}"))
}

fn one_of(value: Option<&String>, names: &str) -> bool {
    value.is_some_and(|value| names.split('|').any(|name| name == value))
}

/// The conditions of which one has to hold.
pub(super) fn alternatives(condition: &str) -> impl Iterator<Item = &str> {
    condition.split(" or ")
}

impl Scene<'_> {
    pub(super) fn holds(&self, conditions: &[String], slots: &Slots) -> Result<bool, String> {
        for condition in conditions {
            if !self.one_holds(condition, slots)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// `focused or slot:text`: one of these is enough.
    fn one_holds(&self, condition: &str, slots: &Slots) -> Result<bool, String> {
        for one in alternatives(condition) {
            let (wanted, one) = match one.strip_prefix('!') {
                Some(one) => (false, one),
                None => (true, one),
            };
            if self.condition(one, slots)? == wanted {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub(super) fn condition(&self, condition: &str, slots: &Slots) -> Result<bool, String> {
        let Some((field, test)) = condition.split_once(':') else {
            return self.named(condition);
        };
        let found = match self.of_control(field, test, slots)? {
            Some(holds) => Some(holds),
            None => self.of_repetition(field, test)?,
        };
        found.ok_or_else(|| format!("unknown condition {condition}"))
    }

    /// A condition of one word: a place among the repetitions, or a state of the control.
    fn named(&self, condition: &str) -> Result<bool, String> {
        Ok(match condition {
            "major-tick" => self.item.is_some_and(|item| {
                let major = self.raw("majorTickMarks").unwrap_or(0.0) as usize;
                super::is_major_tick(item.index, item.count, major)
            }),
            "first" => self.place().is_some_and(Repetition::is_first),
            "last" => self.place().is_some_and(Repetition::is_last),
            "odd" => self.item.is_some_and(Repetition::is_odd),
            // A repetition the control's `index` names, and those below its `value`.
            "current" => self.is_named("index"),
            "filled" => {
                let value = self.control.numbers.get("value").copied().unwrap_or(0.0);
                self.item.is_some_and(|item| item.place() < value)
            }
            name => {
                let state = ControlState::named(name)
                    .ok_or_else(|| format!("unknown condition {condition}"))?;
                self.control.state.contains(&state)
            }
        })
    }

    /// What the control is and what it holds. `None` when `field` asks for something else.
    fn of_control(&self, field: &str, test: &str, slots: &Slots) -> Result<Option<bool>, String> {
        Ok(Some(match field {
            "variant" => one_of(self.control.variant.as_ref(), test),
            "size" => one_of(self.control.size.as_ref(), test),
            // `slot:each:mark-after`: one of the slots `mark-after-1`, `mark-after-2` and so on.
            "slot" => test
                .split('|')
                .any(|name| match name.strip_prefix("each:") {
                    Some(family) => slots.present.keys().any(|slot| {
                        slot.strip_prefix(family)
                            .is_some_and(|rest| rest.starts_with('-'))
                    }),
                    None => slots.present.contains_key(name),
                }),
            // `more:actions=2`: the slot holds more nodes than this.
            "more" => {
                let (name, most) = sides::<usize>(test)?;
                slots.present.get(name).is_some_and(|count| *count > most)
            }
            "odd" => slots.present.get(test).is_some_and(|count| count % 2 == 1),
            // The app states the number, so a default of the look does not count.
            "has" => test
                .split('|')
                .any(|name| self.control.numbers.contains_key(name)),
            "scheme" if test == "dark" => self.scheme == ColorScheme::Dark,
            // `accent:#3584e4|#1c71d8`: the accent color the app gives the control is one of
            // these. `accent:any` holds for every color, `accent:clear` for one that lets
            // something through.
            "accent" => match self.author(P::AccentColor) {
                Some(V::Color { value, .. }) => {
                    let value = color(&value, self)?;
                    let is_clear = value.len() == "#rrggbbaa".len() && !value.ends_with("ff");
                    test.split('|')
                        .any(|one| one == "any" || one == value || (one == "clear" && is_clear))
                }
                Some(_) | None => false,
            },
            // `given:trackGap=none`: the app gives a style of the control this keyword.
            // `given:textShadow`: it gives the style any value.
            "given" => match test.split_once('=') {
                None => self.author(property(test)?).is_some(),
                Some((name, wanted)) => {
                    matches!(self.author(property(name)?), Some(V::Keyword { value }) if value == wanted)
                }
            },
            // `styled:fontSize`: the app gives the control this style itself.
            "styled" => {
                let mut given = false;
                for name in test.split('|') {
                    given |= self.author(property(name)?).is_some();
                }
                given
            }
            // `part:track`: the app gives this part of the control a style of its own.
            "part" => self.said.iter().any(|one| one.part == test),
            // The value lies above a fraction of the range, or above another number of it.
            "above" => {
                let limit = test.parse().or_else(|_| self.number(test));
                let value = self.number("value");
                limit.is_ok_and(|limit| value.is_ok_and(|value| value > limit))
            }
            // `less:value=warning`, `less:brightness=0.5`: one number of the control is less than
            // another, or than this one.
            "less" => {
                let (name, other) = sides::<String>(test)?;
                let other = match other.parse() {
                    Ok(number) => Some(number),
                    Err(_) => self.stated(&other)?,
                };
                let numbers = self.stated(name)?.zip(other);
                numbers.is_some_and(|(value, other)| value < other)
            }
            // `is:hour=7`: a number of the control has this value.
            "is" => {
                let (name, wanted) = sides::<f64>(test)?;
                self.number(name).is_ok_and(|value| value == wanted)
            }
            _ => return Ok(None),
        }))
    }

    /// Where the repetition being drawn stands. `None` when `field` is no such question.
    fn of_repetition(&self, field: &str, test: &str) -> Result<Option<bool>, String> {
        let against = |holds: &dyn Fn(Repetition, f64) -> bool| {
            let both = self.item.zip(self.number(test).ok());
            both.is_some_and(|(item, number)| holds(item, number))
        };
        let is = |index: Option<usize>| {
            let node = index.and_then(|index| self.items.get(index));
            node.is_some_and(|node| node.is(test))
        };
        Ok(Some(match (field, test) {
            // `below:value`: the step this repetition stands for lies below that number.
            ("below", _) => against(&|item, number| item.step() < number),
            ("at", _) => against(&|item, number| item.step() == rounded(number)),
            // The repetition a number names, and those on both sides of it.
            ("current", _) => self.is_named(test),
            ("before", _) => against(&|item, number| item.place() < number),
            ("after", _) => against(&|item, number| item.place() > number),
            // `from:index=-2`: this repetition is the second before the one the number names.
            ("from", _) => {
                let (name, wanted) = sides::<f64>(test)?;
                let number = self.number(name)?;
                self.item
                    .is_some_and(|item| item.place() - number == wanted)
            }
            // `reaches:level=0.5`: the number covers this share of the repetition.
            ("reaches", _) => {
                let (name, share) = sides::<f64>(test)?;
                let number = self.number(name)?;
                self.item.is_some_and(|item| number >= item.place() + share)
            }
            // `column:firstWeekday/7=0`: the repetitions fill rows of 7, the first one from the
            // column that a number of the control names, and this one is in column 0.
            ("column", _) => {
                let (row, wanted) = sides::<f64>(test)?;
                let (from, columns) = row
                    .split_once('/')
                    .and_then(|(from, columns)| Some((from, columns.parse::<f64>().ok()?)))
                    .filter(|(_, columns)| *columns > 0.0)
                    .ok_or_else(|| format!("bad condition {field}:{test}"))?;
                let from = self.number(from)?;
                self.item
                    .is_some_and(|item| item.column(from, columns) == wanted)
            }
            // `item:selected`, `next:row`: the node of a repeated slot, or the one before or
            // after it, is a selected control or a control of this kind.
            ("item", _) => is(self.item.map(|item| item.index)),
            ("previous", _) => is(self.item.and_then(|item| item.index.checked_sub(1))),
            ("next", _) => is(self.item.map(|item| item.index + 1)),
            _ => return Ok(None),
        }))
    }

    /// This repetition, or the place of a control that is itself one of several, which has
    /// an `index` in a `count`.
    fn place(&self) -> Option<Repetition> {
        let number = |name| self.control.numbers.get(name).map(|found| *found as usize);
        self.item.or_else(|| {
            let (index, count) = number("index").zip(number("count"))?;
            Some(Repetition { index, count })
        })
    }

    /// Whether `index` names this repetition, or `index-2`, `index-3` and so on, which a
    /// control has when several are chosen.
    fn is_named(&self, number: &str) -> bool {
        let names = (1_usize..).map(|at| match at {
            1 => number.to_owned(),
            _ => format!("{number}-{at}"),
        });
        names
            .map_while(|name| self.number(&name).ok())
            .any(|number| self.item.is_some_and(|item| item.place() == number))
    }
}
