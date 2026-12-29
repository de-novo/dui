//! Reference tables and provenance form part of the serialized design.
use super::*;
pub(super) fn design(older: bool, host: Js) -> Js {
    let (look, from, sources) = if older {
        (
            "android-material2",
            object([
                ("material3", text("material3")),
                ("newer", text("android-material")),
                ("compose", text("compose")),
                ("views", text("android-views")),
            ]),
            object([
                (
                    "measured",
                    text(
                        "rules/controls/measured/android-material2.v1.json (scripts/platforms/android-host --material --older: the library's own views, drawn by layoutlib)",
                    ),
                ),
                (
                    "drawn",
                    text(
                        "crates/dui-native-map/examples/bridge/surroundings/content/view_builders/material2: plain geometry at the places the host shows",
                    ),
                ),
                (
                    "resources",
                    text(
                        "The styles of Material Components for Android 1.14.0 (Apache-2.0): TextAppearance.MaterialComponents.Badge",
                    ),
                ),
            ]),
        )
    } else {
        (
            "android-material",
            object([
                ("material3", text("material3")),
                ("compose", text("compose")),
                ("views", text("android-views")),
            ]),
            object([
                (
                    "measured",
                    text(
                        "rules/controls/measured/android-material.v1.json (scripts/platforms/android-host --material: the library's own views, drawn by layoutlib)",
                    ),
                ),
                (
                    "drawn",
                    text(
                        "crates/dui-native-map/examples/bridge/surroundings/content/view_builders/material3: plain geometry at the places the host shows",
                    ),
                ),
            ]),
        )
    };
    let result = object([("look", text(look))]);
    if older {
        put(result, "name", text(", the design before Material 3"))
    }
    put(result, "from", from);
    put(result, "sources", sources);
    spread(result, host)
}
