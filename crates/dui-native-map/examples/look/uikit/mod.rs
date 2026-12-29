//! The look of UIKit and SwiftUI controls on iOS 26, from what the UIKit reference host recorded in
//! the runtime of an iPhone (rules/controls/measured/uikit-phone.v1.json) and, for what that
//! runtime does not draw, under Mac Catalyst with the iPad idiom (uikit.v1.json). A size, inset,
//! font or system color comes from UIKit's own answer; a fill, corner or mark that UIKit does not
//! answer comes from the host's picture and is cited as `measured`. A value that Apple documents
//! differently for an iPhone, or that only a Mac window has, is cited as `catalyst`. Every kind the
//! host has not measured comes from the `cupertino` look, which the table extends; the expanded
//! control names each.
use crate::builders::panels::{pad, phone as phone_panels};
use crate::native::*;
use crate::{builders, channels, hex, marks, nearest, over, round};
use dui_native_map::foundation::fact::FactValue as F;
use dui_native_map::foundation::number::js_text;

mod bars;
mod buttons;
mod color_well;
mod find;
mod list;
mod list_content;
mod meters;
mod outline;
mod parts;
pub(crate) mod phone;
mod plain_buttons;
mod ring;
mod row_marks;
mod search;
mod search_bars;
mod sections;
mod sidebar;
mod slider_pictures;
mod sliders;
mod sources;
mod styled_buttons;
mod table;
mod tables;
mod tabs;
mod values;
use parts::*;

/// UIKit covers a pixel by the share of it that lies inside a shape. These kinds stand on whole
/// pixels: a table view, a bar, a search field and SwiftUI place their parts there.
const WHOLE_PIXELS: [&str; 7] = [
    "chip",
    "list",
    "list-row",
    "navigation-bar",
    "search-field",
    "slider",
    "toolbar-button",
];

fn continuous() -> F {
    obj! {
        cornerTopLeftShape: "continuous", cornerTopRightShape: "continuous", cornerBottomRightShape: "continuous",
        cornerBottomLeftShape: "continuous",
    }
}

fn build(f: &Facts, kind: &str) -> Read<F> {
    match kind {
        "back-button" => bars::back_button(f),
        "button" => buttons::button(f),
        "chip" => search::token(f),
        "color-button" => color_well::color_button(f),
        "expander" => outline::expander(f),
        "find-bar" => find::find_bar(f),
        "gauge" => meters::gauge(f),
        "list" => tables::list(f),
        "list-row" => list::list_row(f),
        "list-section" => sections::list_section(f),
        "list-section-header" => tables::section_header(f),
        "navigation-bar" => bars::navigation_bar(f),
        "plain-button" => plain_buttons::plain_button(f),
        "progress-bar" => values::progress(f),
        "progress-ring" => ring::progress_ring(f),
        "row-check" => row_marks::row_check(f),
        "row-handle" => row_marks::row_handle(f),
        "search-field" => search::search(f),
        "slider" => sliders::slider(f),
        "switch" => values::toggle(f),
        "tab-bar" => tabs::tab_bar(f),
        "tab-bar-item" => tabs::tab_bar_item(f),
        "tab-sidebar" => sidebar::tab_sidebar(f),
        "tab-sidebar-item" => sidebar::tab_sidebar_item(f),
        "table" => Ok(table::table()),
        "table-row" => table::table_row(f),
        "toolbar" => bars::toolbar(f),
        "toggle-button" => styled_buttons::toggle(f),
        "toolbar-button" => bars::toolbar_button(f),
        _ => builders::build(f, kind),
    }
}

/// The measured files: the UIKit host under Mac Catalyst and in the runtime of an iPhone, the panels
/// that iOS itself lays out, from pictures of a simulated iPhone and a simulated iPad, and how the
/// colors change in an app with a tint of its own (`apple-looks -- tints uikit`).
pub(crate) const MEASURED: [(&str, &str); 5] = [
    ("mac", "uikit"),
    ("phone", "uikit-phone"),
    ("panels", "ios-panels"),
    ("pad", "ipad-panels"),
    ("tints", "uikit-tints"),
];

/// The facts of the panels, which share the colors and the shapes of the table. Only opaque system
/// colors can be told from a picture without the window behind the panel.
fn beside(f: &Facts, measured: &F) -> Read<Facts> {
    let system = f.system.as_ref().ok_or("no system colors")?;
    let opaque = |(_, entry): &&(String, F)| {
        SCHEMES
            .iter()
            .all(|scheme| entry.string(scheme).is_some_and(|color| color.len() == 7))
    };
    let tokens = F::Record(
        system
            .tokens
            .pairs()
            .iter()
            .filter(opaque)
            .cloned()
            .collect(),
    );
    Ok(f.beside(
        measured,
        System {
            tokens,
            window: system.window.clone(),
        },
    ))
}

/// The ground of the bars as a share of its own color over any page, and what follows it.
fn phone_glass(f: &Facts) -> Read<()> {
    let original = f.remove("barFill").ok_or("no token barFill")?;
    let shade = |scheme: &str, base: f64| {
        let mut colors = [[0.; 3]; 2];
        for (own, id) in colors
            .iter_mut()
            .zip(["navigation-bar-line", "navigation-bar-color"])
        {
            let glass = f.seen(id, "glass", scheme)?;
            let color = glass.field("color").unwrap_or(glass).text();
            *own = rgb(color.ok_or_else(|| format!("{id} has no glass in {scheme}"))?);
        }
        Ok::<_, String>(marks::between([[base; 3], [51., 102., 255.]], colors))
    };
    let entry = obj! { light: shade("light", 255.)?, dark: shade("dark", 0.)?, source: "measured" };
    f.add("barFill", entry.clone())?;
    let same = |own: &F| {
        SCHEMES
            .iter()
            .all(|scheme| own.at(scheme) == original.borrow().at(scheme))
    };
    for (name, own) in f.tokens() {
        if name != "barFill" && same(&own.borrow()) {
            f.replace(&name, entry.clone());
        }
    }
    for (token, name) in [
        ("tabSelected", "selected"),
        ("tabChosen", "chosen"),
        ("tabItem", "item"),
    ] {
        let own = f.token(token).ok_or_else(|| format!("no token {token}"))?;
        for scheme in SCHEMES {
            let color = f
                .seen("tab-bar", name, scheme)?
                .text()
                .ok_or_else(|| format!("tab-bar has no {name} in {scheme}"))?;
            own.borrow_mut().put(scheme, text(color));
        }
    }
    Ok(())
}

/// The table; without `tints`, every color as the pictures show it. Without `phone` it is the look
/// of UIKit under Mac Catalyst, without the kinds that only an iPhone shapes.
pub(crate) fn table(files: &F) -> Read<F> {
    let file = |name: &str| {
        files
            .field(name)
            .ok_or_else(|| format!("no measured file {name}"))
    };
    let (mac, panels) = (file("mac")?, file("panels")?);
    let phone = files.field("phone");
    let measured = phone.map_or_else(
        || Ok(mac.clone()),
        |phone| phone::on_phone(mac, phone, panels),
    )?;
    let mut colors = sources::system_colors(&measured)?;
    let window = facts::colors_of(colors.at("systemBackground"))?;
    if !measured.at("system").at("spacing").is_object() {
        return Err("no spacing of the system font".to_owned());
    }
    let mut f = Facts::new(
        &measured,
        Some(System {
            tokens: colors.clone(),
            window,
        }),
    );
    // Mac Catalyst drew its pictures with its own ink, also where the look has the colors of an iPhone.
    let ink = measured
        .field("colorsOfMac")
        .unwrap_or(measured.at("colors"))
        .at("label");
    f.ink_of_mac = ink.s("light")?.to_owned();
    let mut controls = obj! {};
    for &kind in builders::CONTROLS {
        if phone.is_some() || !phone::SHAPED_BY_PHONE.contains(&kind) {
            controls.put(
                kind,
                build(&f, kind).map_err(|error| format!("{kind}: {error}"))?,
            );
        }
    }
    let of_panels = beside(&f, panels)?;
    spread(&mut controls, &builders::panel_table(&of_panels)?);
    let pad = phone
        .map(|_| file("pad").and_then(|pad| beside(&f, pad)))
        .transpose()?;
    if let Some(pad) = &pad {
        let bars = phone_panels::bars(&of_panels, &controls)?;
        let split = pad::wide(pad, &pad::shared(&f)?, controls.at("split-view"))?;
        spread(&mut controls, &bars);
        controls.put("split-view", split);
        phone_glass(&of_panels)?;
    }
    let bar = phone_panels::ground(&of_panels, controls.at("navigation-bar").clone())?;
    controls.put("navigation-bar", bar);
    let [bar, item] = ["tab-bar", "tab-bar-item"].map(|kind| controls.at(kind).clone());
    let styled = phone_panels::styled(&of_panels, bar, item)?;
    spread(&mut controls, &styled);
    if let Some(pad) = &pad {
        let [bar, item] = ["tab-bar", "tab-bar-item"].map(|kind| controls.at(kind).clone());
        spread(&mut controls, &pad::top(pad, bar, item)?);
    }

    let heights = lines::Heights::of(measured.at("cases"));
    // UIKit sets the letters wider than the default of the system font below 20 points.
    let typed = |size: f64| {
        let spacing = f
            .spacing
            .field(&js_text(size))
            .cloned()
            .unwrap_or_else(|| F::numeric(0.));
        obj! { letterSpacing: spacing, _: heights.line(size) }
    };
    let twins = f.inactive();
    let finished = controls.pairs().iter().map(|(kind, look)| {
        let mut root = lines::typeset(&states::expand(look.at("root"), &twins), &typed);
        if WHOLE_PIXELS.contains(&kind.as_str()) {
            root.put("style", obj! { _: root.at("style"), pixelSnapping: "auto" });
        }
        (kind.clone(), obj! { _: look, root: root })
    });
    let controls = F::Record(finished.collect());
    // Only a Mac window is ever inactive.
    for (token, entry) in f.tokens() {
        let source = token.ends_with("Inactive").then_some("catalyst");
        colors.put(&token, obj! { _: &*entry.borrow(), source: source });
    }
    if let Some(tints) = files.field("tints") {
        tints::shade(
            &mut colors,
            tints.at("cases"),
            ["tint", "tintInactive"],
            "systemBackground",
        )?;
    }
    let base = obj! {
        fontFamily: "system-ui", fontOpticalSize: "auto", fontTracking: "auto", fontSize: 17, fontWeight: 400, pixelSnapping: "none",
        _: typed(17.), textWidthRounding: "device-pixel",
    };
    // An iPhone keeps the fractions of a font's ascent and puts each baseline on the next device pixel;
    // Mac Catalyst has whole points.
    let own_text = obj! { glyphSmoothing: "grayscale", fontMetricsRounding: "none", glyphPlacement: "row-under" };
    let base = if phone.is_some() {
        obj! { _: base, _: own_text }
    } else {
        base
    };
    Ok(obj! {
        schemaVersion: 1,
        look: "uikit",
        system: "iOS 26",
        extends: "cupertino",
        base: base,
        sources: sources::sources(),
        colors: written::sorted(colors),
        glyphs: f.glyphs(),
        controls: controls,
    })
}

/// The same look with the values of Mac Catalyst, with which a picture of Catalyst is compared: it
/// proves how the look is built, and the iPhone's pictures prove the values of the table.
pub(crate) fn table_of_mac(files: &F) -> Read<F> {
    table(&without(files, &["phone", "pad"]))
}

#[cfg(test)]
mod tests;
