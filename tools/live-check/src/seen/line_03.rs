//! 3. Text, colour and size.

use super::{Check, Result};

pub(super) fn check(check: &mut Check<'_>) -> Result<()> {
    check
        .verdict
        .missing
        .push("states outside the live picture and scroll offsets inside cards".into());
    for (name, change) in [
        ("text", &check.plan.text),
        ("color", &check.plan.color),
        ("size", &check.limits.size),
    ] {
        if let Err(error) = check.edits(name, change) {
            check.verdict.missing.push(format!("{name}: {error}"));
        }
    }
    Ok(())
}
