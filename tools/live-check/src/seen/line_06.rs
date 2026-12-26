//! 6. New state or branch.

use super::{Check, Result};

pub(super) fn check(_check: &mut Check<'_>) -> Result<()> {
    Err("no viewer check for new state or branch".into())
}
