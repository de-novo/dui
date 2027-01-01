//! How the colors of the Apple looks change in an app with a tint of its own, for
//! rules/controls/measured/{appkit,uikit}-tints.v1.json. The hosts draw their cases with the tint,
//! and the look is built from those pictures as from the usual ones. Every case is drawn with the
//! first tint. The colors that are more than the tint laid over another color are drawn with
//! several more.
//!
//! AppKit takes the accent of an app whose `NSAccentColorName` names a color of its asset catalog.
//! No setting of the user is read or changed. UIKit takes `UIView.tintColor` on the window and
//! `View.tint(_:)` on the SwiftUI views, as an iPhone and as Mac Catalyst draws them.
use crate::{
    appkit,
    hosts::{Drawing, FIRST, Mac},
    indented,
    native::{Read, spread},
    tint::changed,
    uikit,
};
use dui_native_map::foundation::fact::FactValue as F;

/// None is so dark or so light that the words of a chosen row vanish in one of the schemes.
const ACCENTS: [&str; 8] = [
    "#808080", "#00c7be", "#ff0000", "#00ff00", "#0000ff", "#808000", "#ff9500", "#ffcc00",
];
/// The cases of AppKit with a color that no mix of the accent and one other color gives.
const MIXED: [&str; 6] = [
    "table.source-list-chosen",
    "list.sidebar-one",
    "page-sidebar",
    "progress-ring.determinate",
    "navigation-bar-prominent",
    "button.tinted",
];
/// Those, and the cases with words or a mark on the accent, which turn dark on a bright one.
const INKED: [&str; 11] = [
    MIXED[0],
    MIXED[1],
    MIXED[2],
    MIXED[3],
    MIXED[4],
    MIXED[5],
    "button.default",
    "toggle-button",
    "checkbox",
    "radio-button",
    "segmented-control",
];
/// Two accents on either side of that.
const INKED_IN: [&str; 2] = ["#ff9500", "#ffcc00"];
const TINTS: [&str; 9] = [
    "#000000", "#808080", "#ffffff", "#ff0000", "#00ff00", "#0000ff", "#808000", "#ff9500",
    "#ffcc00",
];
/// The cases of UIKit with glass or a gray that comes from the tint.
const GLASS: [&str; 2] = ["button.prominent-glass", "segmented-control"];

fn drawings<'a>(more: &[&'a str], only: impl Fn(&str) -> &'a [&'a str]) -> Vec<Drawing<'a>> {
    let all = Drawing {
        tint: FIRST,
        only: None,
    };
    let more = more.iter().map(|tint| Drawing {
        tint,
        only: Some(only(tint)),
    });
    std::iter::once(all).chain(more).collect()
}
/// A measured file with the cases of a drawing in their place.
fn redrawn(measured: &F, colors: F, own: &F) -> F {
    let mut cases = measured.at("cases").clone();
    spread(&mut cases, own.at("cases"));
    let mut measured = measured.clone();
    measured.put("colors", colors);
    measured.put("cases", cases);
    measured
}
fn document(source: String, cases: Vec<(String, F)>) -> F {
    F::object([
        ("schemaVersion", F::numeric(1.)),
        ("source", F::Text(source)),
        ("cases", F::Record(cases)),
    ])
}
pub(crate) fn appkit(mac: Mac, measured: &F, host: Option<&str>, reuse: bool) -> Read<F> {
    let host = host.map_or_else(|| mac.appkit_host(), |host| Ok(host.to_owned()))?;
    let usual = appkit::table(measured)?;
    let mut cases = Vec::new();
    let only = |tint: &str| match INKED_IN.contains(&tint) {
        true => &INKED[..],
        false => &MIXED,
    };
    for drawing in drawings(&ACCENTS, only) {
        let own = mac.appkit(&host, drawing, reuse)?;
        let table = appkit::table(&redrawn(measured, own.at("colors").clone(), &own))?;
        let changed = changed(usual.at("colors"), table.at("colors"), 2.)?;
        cases.push((drawing.tint.to_owned(), changed));
    }
    let tools = mac.toolchain()?;
    let source = format!("Measured by scripts/platforms/appkit-tints.mjs with {tools}");
    Ok(document(source, cases))
}
/// `files` holds the measured files of UIKit by the names the look gives them.
pub(crate) fn uikit(mac: Mac, files: &F, host: Option<&str>) -> Read<F> {
    let host = host.map_or_else(|| mac.catalyst_host(), |host| Ok(host.to_owned()))?;
    let phone = mac.phone_host()?;
    // The shades that the look gives its colors come from the file that is measured here.
    let files = indented::without(files, &["tints"]);
    let usual = uikit::table(&files)?;
    let mut cases = Vec::new();
    for drawing in drawings(&TINTS, |_| &GLASS) {
        let mut files = files.clone();
        for (name, own) in [
            ("mac", mac.catalyst(&host, drawing)?),
            ("phone", mac.phone(&phone, drawing)?),
        ] {
            let measured = files.at(name).clone();
            let mut colors = measured.at("colors").clone();
            let tint = own.at("colors").field("tintColor");
            let tint = tint.ok_or_else(|| format!("{name} names no color of the tint"))?;
            colors.put("tintColor", tint.clone());
            files.put(name, redrawn(&measured, colors, &own));
        }
        let changed = changed(usual.at("colors"), uikit::table(&files)?.at("colors"), 0.)?;
        cases.push((drawing.tint.to_owned(), changed));
    }
    let tools = mac.toolchain()?;
    let source = format!(
        "Measured by scripts/platforms/uikit-tints.mjs in the runtime of an iPhone and under Mac Catalyst with the iPad idiom, {tools}"
    );
    Ok(document(source, cases))
}
