//! 5. Screen and relation changes.

use super::{Check, Result};

pub(super) fn check(_check: &mut Check<'_>) -> Result<()> {
    Err("no viewer check for screen and relation changes".into())
}
