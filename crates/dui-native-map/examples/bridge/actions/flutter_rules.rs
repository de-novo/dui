//! The Flutter rules on surroundings as functions of the Node host.
use super::*;

/// The live rules by name. A rule finds its own name in its scope.
pub(super) fn rules() -> Outcome {
    let out = fresh();
    for name in dui_native_map::flutter::names().0 {
        define(
            out,
            text(name),
            builtins::bound("flutter.surroundings", &[]),
        )
    }
    Ok(out)
}
