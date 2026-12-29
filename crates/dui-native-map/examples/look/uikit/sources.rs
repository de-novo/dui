//! Where the values of the look come from, by the name that a control or a color cites.
use super::*;

/// `@` stands for the documentation of Apple.
const DOCS: &str = "https://developer.apple.com/documentation/";
const SOURCES: &[(&str, &str)] = &[
    (
        "measured",
        "rules/controls/measured/uikit-phone.v1.json (scripts/platforms/uikit-host in the runtime of an iPhone) and, for the cases of scripts/platforms/uikit-look/phone.mjs, uikit.v1.json (Mac Catalyst with the iPad idiom)",
    ),
    (
        "catalyst",
        "rules/controls/measured/uikit.v1.json: what Mac Catalyst draws where an iPhone has no such state or Apple documents another value; docs/en/platform-inventory.md lists each",
    ),
    (
        "colors",
        "https://developer.apple.com/design/human-interface-guidelines/color",
    ),
    ("elementColors", "@uikit/ui-element-colors"),
    ("button", "@uikit/uibutton/configuration"),
    ("plainButton", "@uikit/uibutton/buttontype"),
    ("toggleButton", "@swiftui/togglestyle/button"),
    ("switch", "@uikit/uiswitch"),
    ("slider", "@uikit/uislider"),
    ("progress", "@uikit/uiprogressview"),
    ("ring", "@uikit/uiactivityindicatorview"),
    ("field", "@uikit/uitextfield"),
    ("secretField", "@uikit/uitextinputtraits/issecuretextentry"),
    ("swiftLink", "@swiftui/link"),
    ("divider", "@swiftui/divider"),
    ("textCursor", "@uikit/uistandardtextcursorview"),
    ("scrollView", "@uikit/uiscrollview"),
    ("refresh", "@uikit/uirefreshcontrol"),
    ("textView", "@uikit/uitextview"),
    (
        "selection",
        "docs/en/platform-inventory.md, the selected text of a field, measured on an iPhone 17 Pro with iOS 26.5",
    ),
    ("search", "@uikit/uisearchtextfield"),
    ("find", "@uikit/uifindinteraction"),
    ("segmented", "@uikit/uisegmentedcontrol"),
    ("stepper", "@uikit/uistepper"),
    ("outline", "@swiftui/disclosuregroup"),
    ("labeled", "@swiftui/labeledcontent"),
    ("iconLabel", "@swiftui/label"),
    ("picker", "@swiftui/picker"),
    ("group", "@swiftui/controlgroup"),
    ("split", "@uikit/uisplitviewcontroller"),
    ("alert", "@uikit/uialertcontroller"),
    ("label", "@uikit/uilabel"),
    ("editMenu", "@uikit/uieditmenuinteraction"),
    ("menu", "@uikit/uimenu"),
    ("paste", "@uikit/uipastecontrol"),
    ("popover", "@uikit/uipopoverpresentationcontroller"),
    ("sheet", "@uikit/uisheetpresentationcontroller"),
    ("colorWell", "@uikit/uicolorwell"),
    ("gauge", "@swiftui/gauge"),
    ("groupBox", "@swiftui/groupbox"),
    ("pageControl", "@uikit/uipagecontrol"),
    ("calendar", "@uikit/uicalendarview"),
    ("datePicker", "@uikit/uidatepicker"),
    ("empty", "@uikit/uicontentunavailableview"),
    ("listCell", "@uikit/uilistcontentconfiguration"),
    ("section", "@swiftui/section"),
    ("tableView", "@uikit/uitableview"),
    ("tableHeader", "@uikit/uitableviewheaderfooterview"),
    ("navigation", "@uikit/uinavigationbar"),
    ("tabs", "@uikit/uitabbar"),
    ("table", "@swiftui/table"),
    ("colorSheet", "@uikit/uicolorpickerviewcontroller"),
    ("fontSheet", "@uikit/uifontpickerviewcontroller"),
    ("dictionarySheet", "@uikit/uireferencelibraryviewcontroller"),
    ("shareSheet", "@uikit/uiactivityviewcontroller"),
    ("formats", "@uikit/uitextformattingviewcontroller"),
    ("filePanel", "@uikit/uidocumentpickerviewcontroller"),
    ("launchScreen", "@swiftui/documentlaunchview"),
    (
        "drawn",
        "scripts/platforms/shapes.mjs: plain geometry at the box, vertices and stroke the host measured; no symbol is copied",
    ),
];
pub(super) fn sources() -> F {
    let full =
        |&(name, place): &(&str, &str)| (name.to_owned(), F::Text(place.replacen('@', DOCS, 1)));
    F::Record(SOURCES.iter().map(full).collect())
}

/// The system colors the table names, by token, with where each is documented. The HIG documents
/// the values of the standard colors for iOS 26; the element colors have no published values.
const SYSTEM_COLORS: [(&str, &str); 14] = [
    ("tint", "elementColors"),
    ("label", "elementColors"),
    ("secondaryLabel", "elementColors"),
    ("tertiaryLabel", "elementColors"),
    ("placeholderText", "elementColors"),
    ("systemFill", "elementColors"),
    ("secondarySystemFill", "elementColors"),
    ("tertiarySystemFill", "elementColors"),
    ("quaternarySystemFill", "elementColors"),
    ("separator", "elementColors"),
    ("systemBackground", "elementColors"),
    ("secondarySystemBackground", "elementColors"),
    ("systemBlue", "colors"),
    ("systemGray", "colors"),
];
/// The values the HIG documents for iOS 26 (Color, "System colors"). A measured value that
/// differs is what Mac Catalyst draws.
fn documented(token: &str) -> Option<[&'static str; 2]> {
    match token {
        "systemBlue" => Some(["#0088ff", "#0091ff"]),
        "systemGray" => Some(["#8e8e93"; 2]),
        _ => None,
    }
}
pub(super) fn system_colors(measured: &F) -> Read<F> {
    let mut colors = obj! {};
    for (token, source) in SYSTEM_COLORS {
        // The UIColor of the tint has another name.
        let name = if token == "tint" { "tintColor" } else { token };
        let own = facts::colors_of(measured.at("colors").at(name))
            .map_err(|error| format!("{name}: {error}"))?;
        let differs =
            documented(token).is_some_and(|known| known != own.each_ref().map(String::as_str));
        let source = if differs { "catalyst" } else { source };
        // The style property with which an app replaces the color on one control.
        let author = (token == "tint").then_some("accentColor");
        colors.put(
            token,
            obj! { light: &own[0], dark: &own[1], source: source, author: author },
        );
    }
    Ok(colors)
}
