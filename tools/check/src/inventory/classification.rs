//! Classify declarations, independently of the presence of a converter.
//! A declaration can participate in a style without being an assignable property.
mod android;
use super::facts::Declaration;
use serde::Serialize;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    Style,
    Value,
    Condition,
    Container,
    Alias,
    Excluded,
    Unclassified,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Decision {
    pub role: Role,
    pub reason: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub surface: Option<&'static str>,
}

pub(super) const fn decide(role: Role, reason: &'static str) -> Decision {
    Decision {
        role,
        reason,
        surface: None,
    }
}
pub(super) const fn surface(name: &'static str, reason: &'static str) -> Decision {
    Decision {
        role: Role::Style,
        reason,
        surface: Some(name),
    }
}

pub fn classify(d: &Declaration, mapped: bool) -> Decision {
    let path = d.path.as_str();
    let attr = &d.attributes;
    match (d.platform.as_str(), d.kind.as_str()) {
        ("Web", _) => web(d),
        ("GTK", "gtk-css") => surface("gtk-css", "gtk-css-property-table"),
        ("GTK", "gtk-media") => decide(Role::Condition, "media-feature"),
        ("GTK", "gir-member") => decide(Role::Value, "enum-or-flag"),
        ("Qt", "qml-type") => decide(Role::Container, "qml-component"),
        ("Qt", "qml-enum") => decide(Role::Value, "qml-enumeration"),
        ("Qt", "qml-property")
            if attr["receivers"].as_array().is_none_or(Vec::is_empty) && !mapped =>
        {
            decide(
                Role::Unclassified,
                "check-grouped-attached-or-private-property",
            )
        }
        ("WinUI", "winui-identifier") => decide(Role::Alias, "dependency-property-identifier"),
        ("WinUI", "winui-type") | ("Flutter", "dart-class") => {
            decide(Role::Container, "declaring-type")
        }
        ("WinUI", "winui-event") => decide(Role::Condition, "event-not-a-property"),
        ("ReactNative", "rn-composition") => decide(Role::Container, "flow-composition"),
        ("ReactNative", "rn-field") if path == "ViewStyle.pointerEvents" => {
            decide(Role::Condition, "hit-testing-input")
        }
        ("ReactNative", "rn-field") if path == "TextStyle.userSelect" => {
            decide(Role::Condition, "selection-behaviour")
        }
        ("ReactNative", "rn-field") => surface("flow-field", "style-sheet-field"),
        ("GPUI", "gpui-field") => match path {
            "Style.debug" | "Style.debug_below" => decide(Role::Excluded, "debug-build-only"),
            "Style.restrict_scroll_to_axis" | "Style.allow_concurrent_scroll" => {
                decide(Role::Condition, "scroll-interaction-policy")
            }
            "Style.text" => decide(
                Role::Container,
                "text-refinement-fields-counted-individually",
            ),
            // The pointer has an on-screen appearance even in the absence of a
            // corresponding still-frame capture or an executable input converter.
            _ => surface("style-field", "public-style-or-text-field"),
        },
        ("GPUI", "gpui-component") => decide(Role::Value, "compound-style-component"),
        ("GPUI", "gpui-variant") => decide(Role::Value, "style-enum-variant"),
        ("GPUI", "gpui-highlight") => surface("highlight-field", "text-run-override"),
        ("Flutter", "dart-enum-value") => decide(Role::Value, "enum-constant"),
        ("Flutter", "dart-parameter") if attr["fieldFormal"] == true => {
            decide(Role::Alias, "constructor-field-initializer")
        }
        ("Flutter", "dart-parameter") => decide(
            Role::Unclassified,
            "resolve-constructor-and-inherited-arguments",
        ),
        ("Android", "android-manifest" | "android-attr") => android::xml(d),
        ("Android", "android-type") => decide(Role::Container, "declaring-type"),
        ("Android", "android-field") if attr["descriptor"] == "Landroid/os/Parcelable$Creator;" => {
            decide(Role::Excluded, "parcel-serialization")
        }
        ("Android", "android-field")
            if attr["modifiers"] == serde_json::json!(["final", "static"]) =>
        {
            decide(Role::Value, "static-final-symbol")
        }
        ("Compose", _) if attr["kotlin"]["public"] == false => {
            decide(Role::Excluded, "non-public-kotlin-declaration-or-owner")
        }
        ("Compose", _) if attr["kotlin"]["public"] == true => {
            if mapped {
                decide(
                    Role::Style,
                    "public-kotlin-declaration-with-model-destination",
                )
            } else {
                decide(
                    Role::Unclassified,
                    "public-kotlin-screen-effect-not-reviewed",
                )
            }
        }
        ("Compose", "compose-field" | "compose-ctor" | "compose-method") => {
            decide(Role::Unclassified, "jvm-abi-is-not-kotlin-source-identity")
        }
        ("iOS" | "macOS", _) if attr["available"] == false => {
            decide(Role::Excluded, "sdk-unavailable-for-target")
        }
        ("iOS" | "macOS", "swift.enum.case") => decide(Role::Value, "enum-case"),
        ("iOS" | "macOS", "swift.class" | "swift.enum" | "swift.struct" | "swift.protocol") => {
            decide(Role::Container, "declaring-type")
        }
        // Count these as evidence of a visible input only at the proven
        // declaration. No completeness claim for the owner's SDK family.
        _ if mapped => decide(Role::Style, "published-declaration-with-model-destination"),
        _ => decide(Role::Unclassified, "screen-effect-not-reviewed"),
    }
}

pub fn unmatched(d: &Declaration) -> Decision {
    let reason = match (d.platform.as_str(), d.kind.as_str()) {
        ("Compose", _) => "public-api-to-release-abi-not-joined",
        ("Web", "element") => "element-default-and-presentation-inputs-not-expanded",
        ("Flutter", "dartdoc-inherited") => "inherited-owner-needs-verification",
        ("macOS", "property" | "method") => "header-not-joined-to-symbol-identity",
        ("Android", "method") => "no-exact-sdk-parameter-match",
        _ => "no-exact-match-in-pinned-surface",
    };
    decide(Role::Unclassified, reason)
}

// A property, a grammar term used in it and a rule controlling whether it is
// applied have different denominators. Keep paged and speech facts available
// for inspection even though the target is an on-screen document.
fn web(d: &Declaration) -> Decision {
    let name = d.path.as_str();
    match d.kind.as_str() {
        "css-property" if d.attributes["legacyAliasOf"].is_string() => {
            decide(Role::Alias, "webref-legacy-alias")
        }
        "css-property"
            if d.identity
                .starts_with("https://drafts.csswg.org/css-speech-1/") =>
        {
            decide(Role::Excluded, "aural-output-only")
        }
        "css-property" if name == "page" => decide(Role::Excluded, "named-page-selection"),
        "css-property"
            if matches!(
                name,
                "nav-up"
                    | "nav-down"
                    | "nav-left"
                    | "nav-right"
                    | "spatial-navigation-contain"
                    | "spatial-navigation-action"
                    | "spatial-navigation-function"
                    | "reading-flow"
                    | "reading-order"
            ) =>
        {
            decide(Role::Condition, "focus-or-reading-order")
        }
        "css-property"
            if matches!(
                name,
                "touch-action"
                    | "user-select"
                    | "-webkit-user-select"
                    | "pointer-events"
                    | "interactivity"
            ) =>
        {
            decide(Role::Condition, "input-and-selection-policy")
        }
        "css-property" => surface("css-property", "webref-property-definition"),
        "css-selector" => decide(Role::Condition, "selector-or-pseudo-element"),
        "css-type" | "css-function" => decide(Role::Value, "value-grammar"),
        "css-at-rule"
            if d.identity
                .starts_with("https://drafts.csswg.org/css-page-3/") =>
        {
            decide(Role::Excluded, "page-box-only")
        }
        "css-at-rule"
            if matches!(
                name,
                "@media"
                    | "@container"
                    | "@supports"
                    | "@when"
                    | "@else"
                    | "@starting-style"
                    | "@scope"
                    | "@navigation"
            ) =>
        {
            decide(Role::Condition, "rule-applicability")
        }
        "css-at-rule" => decide(Role::Container, "at-rule"),
        "css-descriptor" => match name.split_once('/') {
            Some(("@media" | "@container", _)) => {
                decide(Role::Condition, "media-or-container-feature")
            }
            Some(("@page", _)) => decide(Role::Excluded, "page-box-only"),
            Some(("@counter-style", "speak-as")) => decide(Role::Excluded, "aural-output-only"),
            Some(("@property" | "@function", _)) => decide(Role::Value, "custom-value-definition"),
            Some(("@font-face" | "@font-feature-values" | "@font-palette-values", _)) => {
                surface("font-descriptor", "font-rule-descriptor")
            }
            Some(("@counter-style", _)) => {
                surface("counter-descriptor", "counter-style-descriptor")
            }
            Some(("@view-transition", _)) => decide(Role::Condition, "transition-selection"),
            Some(("@color-profile" | "@environment-map", _)) => {
                decide(Role::Value, "color-or-lighting-resource")
            }
            _ => decide(Role::Unclassified, "at-rule-descriptor-needs-context"),
        },
        _ => decide(Role::Unclassified, "unknown-webref-category"),
    }
}
