//! The kinds that the tables name and no area brings yet, with the area that will bring each.
//! The register takes them, and a fact of such a kind gives `unresolved` with the reason that it is
//! not ported yet. The list only shrinks: a test fails when a kind here is registered by an area or
//! no longer named by a table, and the file goes with the last of them.

use crate::foundation::register::NotPorted;

macro_rules! not_ported {
    ($($kind:literal => $area:literal,)*) => {
        &[$(NotPorted { kind: $kind, area: $area },)*]
    };
}

pub const NOT_PORTED: &[NotPorted] = not_ported! {
    "owner" => "foundation",
    "reactNativeShadow" => "react-native",
};
