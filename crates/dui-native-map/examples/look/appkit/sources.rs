//! Where each value of the table comes from.
use super::*;

const DOCS: &str = "https://developer.apple.com/documentation/";
/// `@` stands for the documentation of AppKit, `~` for that of SwiftUI.
const SOURCES: [(&str, &str); 58] = [
    (
        "measured",
        "rules/controls/measured/appkit.v1.json (scripts/platforms/appkit-host)",
    ),
    ("colors", "@nscolor/ui_element_colors"),
    ("alert", "@nsalert"),
    ("font", "@nsfont/systemfontsize(for:)"),
    ("button", "@nsbutton"),
    (
        "checkbox",
        "@nsbutton/init(checkboxwithtitle:target:action:)",
    ),
    (
        "radio",
        "@nsbutton/init(radiobuttonwithtitle:target:action:)",
    ),
    ("radioGroup", "~radiogrouppickerstyle"),
    ("switch", "@nsswitch"),
    ("menu", "@nsmenu"),
    ("menuItem", "@nsmenuitem"),
    ("menuPalette", "@nsmenu/presentationstyle-swift.property"),
    ("popover", "@nspopover"),
    ("scrollbar", "@nsscroller"),
    ("slider", "@nsslider"),
    ("progress", "@nsprogressindicator"),
    ("level", "@nslevelindicator"),
    (
        "levelTicks",
        "rules/controls/measured/appkit-level-ticks.json",
    ),
    ("field", "@nstextfield"),
    ("form", "~form"),
    ("iconLabel", "~label"),
    ("popup", "@nspopupbutton"),
    ("segmented", "@nssegmentedcontrol"),
    ("combo-button", "@nscombobutton"),
    ("path", "@nspathcontrol"),
    ("stepper", "@nsstepper"),
    ("datePicker", "@nsdatepicker"),
    ("textView", "@nstextview"),
    ("search", "@nssearchfield"),
    ("combo", "@nscombobox"),
    (
        "drawn",
        "scripts/platforms/shapes.mjs: plain geometry at the box, vertices and stroke the host measured; no symbol is copied",
    ),
    ("box", "@nsbox"),
    ("row", "@nstablerowview"),
    ("table", "@nstableview/style-swift.enum"),
    ("list", "~list"),
    ("section", "~section"),
    ("disclosure", "~disclosuregroup"),
    ("browser", "@nsbrowser"),
    ("rules", "@nsruleeditor"),
    ("scrubber", "@nsscrubber"),
    ("ruler", "@nsrulerview"),
    ("swipe", "@nstableviewrowaction"),
    ("suggestions", "@nstextsuggestionsdelegate"),
    ("touchBar", "@nstouchbar"),
    ("colorWell", "@nscolorwell"),
    ("colorPanel", "@nscolorpanel"),
    ("drawer", "@nsdrawer"),
    ("fontPanel", "@nsfontpanel"),
    ("statusItem", "@nsstatusitem"),
    ("find", "@nstextview/usesfindbar"),
    ("sheet", "~view/sheet(ispresented:ondismiss:content:)"),
    ("splitView", "@nssplitview"),
    ("tabView", "@nstabview"),
    ("image", "@nsimageview/framestyle"),
    ("window", "@nswindow"),
    ("bar", "@nswindow/toolbarstyle-swift.property"),
    ("toolbar", "@nstoolbaritem"),
    ("group", "@nstoolbaritemgroup"),
];

pub(super) fn sources() -> F {
    let full = |&(name, place): &(&str, &str)| {
        let place = place.replacen('@', &format!("{DOCS}appkit/"), 1).replacen(
            '~',
            &format!("{DOCS}swiftui/"),
            1,
        );
        (name.to_owned(), F::Text(place))
    };
    F::Record(SOURCES.iter().map(full).collect())
}
