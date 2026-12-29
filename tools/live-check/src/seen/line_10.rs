//! 10. Restart and reload.

use super::{Check, Result};

pub(super) fn check(check: &mut Check<'_>) -> Result<()> {
    check.edits("reload", &check.plan.reload)
}
