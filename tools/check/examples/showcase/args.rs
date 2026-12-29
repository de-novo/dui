//! Named options in any order, with the remaining values in their order.
use crate::{Result, USAGE};
use std::collections::BTreeMap;

#[derive(Default)]
pub(crate) struct Args {
    values: BTreeMap<String, Vec<String>>,
    flags: Vec<String>,
    pub(crate) rest: Vec<String>,
}

impl Args {
    pub(crate) fn parse(args: &[String], values: &[&str], flags: &[&str]) -> Result<Self> {
        let mut parsed = Self::default();
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            let Some(option) = arg.strip_prefix("--") else {
                parsed.rest.push(arg.clone());
                continue;
            };
            let (name, inline) = match option.split_once('=') {
                Some((name, value)) => (name, Some(value.to_owned())),
                None => (option, None),
            };
            if values.contains(&name) {
                let value = inline
                    .or_else(|| args.next().filter(|s| !s.starts_with("--")).cloned())
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| format!("Missing value for --{name}\n{USAGE}"))?;
                parsed
                    .values
                    .entry(name.to_owned())
                    .or_default()
                    .push(value);
            } else {
                ensure!(
                    flags.contains(&name) && inline.is_none(),
                    "Unknown option {arg}\n{USAGE}"
                );
                parsed.flags.push(name.to_owned());
            }
        }
        Ok(parsed)
    }

    /// Refuses the options of another mode and a wrong number of remaining values, so that a
    /// contradictory command never starts.
    pub(crate) fn expect(&self, options: &[&str], values: usize) -> Result {
        let mut names = self.values.keys().chain(&self.flags);
        ensure!(
            self.rest.len() == values && names.all(|name| options.contains(&name.as_str())),
            "{USAGE}"
        );
        Ok(())
    }

    pub(crate) fn flag(&self, name: &str) -> bool {
        self.flags.iter().any(|s| s == name)
    }

    pub(crate) fn all(&self, name: &str) -> &[String] {
        self.values.get(name).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn get(&self, name: &str) -> Option<&str> {
        self.all(name).last().map(String::as_str)
    }

    pub(crate) fn required(&self, name: &str) -> Result<&str> {
        self.get(name)
            .ok_or_else(|| format!("Missing --{name}\n{USAGE}").into())
    }

    /// The selected project keys, or `None` for the whole catalog.
    pub(crate) fn only(&self) -> Option<Vec<&str>> {
        self.get("only").map(|keys| keys.split(',').collect())
    }
}
