//! 4. Shared edits.

use super::{Check, Result};

pub(super) fn check(check: &mut Check<'_>) -> Result<()> {
    check
        .verdict
        .missing
        .push("changed-screen marks are absent from the paint report".into());
    check.edits("shared", &check.plan.shared)
}
