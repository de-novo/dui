//! The cases of the UIKit host as an iPhone answers them (uikit-phone.mjs), and those of Mac
//! Catalyst (uikit-controls.mjs) for the rest: a case that the runtime of the iPhone cannot draw,
//! and the window of a Mac that is not the active one. Every device has its own values for the colors
//! of the system, so a case of the Mac takes those of the iPhone.
use super::*;
use std::collections::BTreeMap;

/// The knobs of glass that the same runtime leaves out, by the probe that reads them: their place is
/// the Mac's, and their color that of the control on the page of a started iPhone (`stands` in
/// tools/check/examples/ios-panels/places/knob.rs), where it is there.
pub(crate) fn knob_of(kind: &str) -> Option<&'static str> {
    match kind {
        "slider" => Some("thumb"),
        "switch" => Some("knob"),
        "segmented-control" => Some("selected"),
        _ => None,
    }
}
/// The weight of the chosen title on the page of a started iPhone. The ink of the bare runtime lies
/// halfway between two weights there; in the picture `knob-segments` 4 pixels differ with the lighter
/// one and 71 with the heavier.
const CHOSEN_TITLE: &str = "medium";
/// The kinds that an iPhone gives another shape than Mac Catalyst does: nothing of the Mac's says how
/// they look.
pub(crate) const SHAPED_BY_PHONE: [&str; 5] = [
    "color-button",
    "alert-dialog",
    "refresh-indicator",
    "scrollbar",
    "text-cursor",
];
fn measured<'a>(one: &'a F, scheme: &str) -> &'a F {
    one.at("scenes").at(scheme).at("measured")
}
fn with_knobs(phone: &F, mac: &F, page: Option<&F>) -> F {
    // A case without probes only says where its parts stand.
    let answered = SCHEMES
        .iter()
        .all(|scheme| measured(phone, scheme).is_object() && measured(mac, scheme).is_object());
    let Some(name) = phone.string("kind").and_then(knob_of).filter(|_| answered) else {
        return phone.clone();
    };
    let mut scenes = obj! {};
    for scheme in SCHEMES {
        let own = measured(phone, scheme);
        let knob = measured(mac, scheme).field(name).map(|value| {
            // The color of the knob on the page of a started iPhone.
            let color = page
                .and_then(|page| measured(page, scheme).field(name))
                .or_else(|| value.field("color"));
            obj! { _: value, color: color.cloned() }
        });
        let title = own
            .field("selectedWeight")
            .map(|title| obj! { _: title, weight: CHOSEN_TITLE });
        let probes = obj! { _: own, [name]: knob, selectedWeight: title };
        scenes.put(
            scheme,
            obj! { _: phone.at("scenes").at(scheme), measured: probes },
        );
    }
    obj! { _: phone, scenes: scenes }
}

/// The font that the picture of the Mac shows more clearly than that of the iPhone.
fn font(phone: &F, mac: &F) -> F {
    let far = |probe: &F| probe.at("distance").number();
    let clearer = far(phone)
        .zip(far(mac))
        .is_some_and(|(own, other)| own - other >= 0.05);
    let same = ["fontSize", "weight"]
        .iter()
        .all(|key| phone.field(key) == mac.field(key));
    if !clearer || same {
        return phone.clone();
    }
    let mut out = phone.clone();
    for key in ["fontSize", "weight", "top", "bearing", "distance"] {
        write(&mut out, key, mac.field(key));
    }
    let number = |probe: &F, key: &str| probe.at(key).number().unwrap_or(f64::NAN);
    let height = number(phone, "lineHeight") / number(phone, "fontSize") * number(mac, "fontSize");
    write(&mut out, "lineHeight", round(height));
    out
}
/// The probe of the iPhone with what changes in a window of the Mac that is not the active one.
fn dimmed(phone: F, active: Option<&F>, inactive: Option<&F>) -> F {
    let Some((active, inactive)) = active
        .zip(inactive)
        .filter(|(active, inactive)| active != inactive)
    else {
        return phone;
    };
    if !phone.is_object() {
        return inactive.clone();
    }
    match inactive.field("color") {
        Some(color) if Some(color) != active.field("color") => obj! { _: phone, color: color },
        _ => phone,
    }
}
fn merged(phone: &F, mac: &F, page: Option<&F>) -> Read<F> {
    let phone = with_knobs(phone, mac, page);
    let mut scenes = obj! {};
    for scheme in SCHEMES {
        let own = phone.at("scenes").at(scheme);
        let dim = format!("{scheme}-inactive");
        let (active, inactive) = (measured(mac, scheme), measured(mac, &dim));
        if !own.is_object() && (active.is_object() || inactive.is_object()) {
            return Err(format!("the iPhone has no {scheme} scene"));
        }
        let probes: Vec<_> = own
            .at("measured")
            .pairs()
            .iter()
            .map(|(name, probe)| (name, font(probe, active.at(name))))
            .collect();
        let of = |dims: bool| {
            let values = probes.iter().map(|(name, value)| {
                let value = value.clone();
                (
                    (*name).clone(),
                    if dims {
                        dimmed(value, active.field(name), inactive.field(name))
                    } else {
                        value
                    },
                )
            });
            obj! { _: own, measured: F::Record(values.collect()) }
        };
        let normal = if own.at("measured").is_object() && active.is_object() {
            of(false)
        } else {
            own.clone()
        };
        let other = if inactive.is_object() {
            of(true)
        } else {
            normal.clone()
        };
        scenes.put(scheme, normal);
        scenes.put(&dim, other);
    }
    Ok(obj! { _: phone, scenes: scenes })
}

/// The colors of the system that the two devices give different values, each as a pair for the light
/// and the dark: as the color itself, and as it looks over the window.
fn system_pairs(mac: &F, phone: &F) -> Read<Vec<[Pair; 2]>> {
    let [of_mac, of_phone] = [mac.at("colors"), phone.at("colors")];
    let windows = [
        facts::colors_of(of_mac.at("systemBackground"))?,
        facts::colors_of(of_phone.at("systemBackground"))?,
    ];
    let shown = |color: &Pair, window: &Pair| {
        [0, 1].map(|i| hex(over(channels(&color[i]), channels(&window[i]))))
    };
    let mut pairs = Vec::new();
    for (name, color) in of_mac.pairs() {
        let named = |error: String| format!("{name} {error}");
        let (color, own) = (
            facts::colors_of(color).map_err(named)?,
            facts::colors_of(of_phone.at(name)).map_err(named)?,
        );
        let over_window = [shown(&color, &windows[0]), shown(&own, &windows[1])];
        pairs.push([color, own]);
        pairs.push(over_window);
    }
    Ok(pairs)
}
/// The two values with the colors of the iPhone, where both hold one system color of the Mac.
fn translated(light: &F, dark: &F, pairs: &[[Pair; 2]]) -> [F; 2] {
    if let (Some(one), Some(other)) = (light.text(), dark.text()) {
        let found = pairs
            .iter()
            .find(|[from, _]| from[0] == one && from[1] == other);
        return found.map_or_else(
            || [light.clone(), dark.clone()],
            |[_, to]| to.each_ref().map(|color| text(color)),
        );
    }
    let [mut first, mut second] = [light.clone(), dark.clone()];
    for (name, value) in light.pairs() {
        if let Some(other) = dark.field(name) {
            let [one, two] = translated(value, other, pairs);
            first.put(name, one);
            second.put(name, two);
        }
    }
    [first, second]
}

/// A case of the Mac in the system colors of the iPhone: those of its labels, and those that its
/// pictures show over the window.
fn recolored(one: &F, pairs: &[[Pair; 2]]) -> F {
    let mut scenes = one.at("scenes").clone();
    for suffix in ["", "-inactive"] {
        let names = SCHEMES.map(|scheme| format!("{scheme}{suffix}"));
        let [light, dark] = names.each_ref().map(|name| measured(one, name));
        if light.is_object() && dark.is_object() {
            for (name, probes) in names.iter().zip(translated(light, dark, pairs)) {
                scenes.put(
                    name,
                    obj! { _: one.at("scenes").at(name), measured: probes },
                );
            }
        }
    }
    let label = |label: &F| {
        let color = label.at("color");
        if !color.has("dark") {
            return label.clone();
        }
        let [light, dark] = translated(color.at("light"), color.at("dark"), pairs);
        obj! { _: label, color: obj! { light: light, dark: dark } }
    };
    let labels = one
        .at("parts")
        .field("labels")
        .map(|labels| labels.items().iter().map(label).collect::<Vec<_>>());
    let parts = labels.map(|labels| obj! { _: one.at("parts"), labels: labels });
    obj! { _: one, scenes: scenes, parts: parts }
}

/// The measured document that the look is made from. `panels` holds the controls that a started
/// iPhone showed.
pub(super) fn on_phone(mac: &F, phone: &F, panels: &F) -> Read<F> {
    let stands = |(_, one): &'_ (String, F)| one.string("stands").map(str::to_owned);
    let pages: BTreeMap<_, _> = panels
        .at("cases")
        .pairs()
        .iter()
        .filter_map(|entry| Some((stands(entry)?, &entry.1)))
        .collect();
    let pairs = system_pairs(mac, phone)?;
    let answered = |one: &F| {
        crate::selection::reason(
            one.string("kind").unwrap_or_default(),
            one.string("variant").unwrap_or_default(),
        )
        .is_none()
    };
    let (of_mac, of_phone) = (mac.at("cases"), phone.at("cases"));
    let mut cases = of_mac.clone();
    for (id, one) in of_mac.pairs() {
        if !of_phone.field(id).is_some_and(answered) {
            cases.put(id, recolored(one, &pairs));
        }
    }
    for (id, one) in of_phone.pairs().iter().filter(|(_, one)| answered(one)) {
        let one = merged(one, of_mac.at(id), pages.get(id).copied())
            .map_err(|error| format!("{id}: {error}"))?;
        cases.put(id, one);
    }
    Ok(
        obj! { _: mac, system: phone.at("system"), colors: phone.at("colors"), colorsOfMac: mac.at("colors"), cases: cases },
    )
}
