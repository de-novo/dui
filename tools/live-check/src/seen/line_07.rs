//! 7. Compile error.

use super::{Check, Result};

pub(super) fn check(check: &mut Check<'_>) -> Result<()> {
    check.errors(7)
}
