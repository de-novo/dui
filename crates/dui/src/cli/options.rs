//! Owns reading option values, and the messages for missing and invalid ones.

use crate::ports::failure;
use serde_json::Value;
use std::{ffi::OsString, path::Path, slice, str::FromStr};

pub(super) type Failure = (u8, Value);

/// The arguments of one command, read from left to right.
pub(super) struct Arguments<'a>(slice::Iter<'a, OsString>);

impl<'a> Iterator for Arguments<'a> {
    type Item = &'a OsString;

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next()
    }
}

impl<'a> Arguments<'a> {
    pub(super) fn new(arguments: &'a [OsString]) -> Self {
        Self(arguments.iter())
    }

    /// The value that follows `option`.
    pub(super) fn value(&mut self, option: &str) -> Result<&'a OsString, Failure> {
        self.next().ok_or_else(|| missing(option))
    }

    pub(super) fn path(&mut self, option: &str) -> Result<&'a Path, Failure> {
        self.value(option).map(Path::new)
    }

    pub(super) fn text(&mut self, option: &str) -> Result<&'a str, Failure> {
        self.value(option)?.to_str().ok_or_else(|| missing(option))
    }

    pub(super) fn number<T: FromStr>(&mut self, option: &str) -> Result<T, Failure> {
        self.text(option)?
            .parse()
            .map_err(|_| failure(2, &format!("invalid {option}")))
    }
}

fn missing(option: &str) -> Failure {
    failure(2, &format!("missing value for {option}"))
}
