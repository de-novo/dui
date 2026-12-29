//! 16. Branch switch.

use super::{Check, Result};

pub(super) fn check(_check: &mut Check<'_>) -> Result<()> {
    Err("no viewer check for branch switch".into())
}
