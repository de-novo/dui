//! 17. Rapid saves.

use super::{Check, Result};

pub(super) fn check(check: &mut Check<'_>) -> Result<()> {
    check.edits("burst", &check.plan.text)
}
