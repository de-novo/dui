//! 1. Source map at startup.

use super::{Check, Result};

pub(super) fn check(_check: &mut Check<'_>) -> Result<()> {
    Err("no viewer check for source map at startup".into())
}
