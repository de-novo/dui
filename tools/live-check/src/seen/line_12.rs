//! 12. Backend unavailable.

use super::{Check, Result};

pub(super) fn check(_check: &mut Check<'_>) -> Result<()> {
    Err("no viewer check for backend unavailable".into())
}
