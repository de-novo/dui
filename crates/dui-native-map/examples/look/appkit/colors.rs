//! The color well in its three styles, and the wheel of colors that it shares with the buttons
//! of the Touch Bar.
use super::*;
use fills::{layers, middle, percent, stop};

fn px(value: i32) -> F {
    obj! { value: value, unit: "px" }
}
/// Colors in even steps along a line.
pub(super) fn line(angle: i32, colors: &[&str]) -> F {
    let last = colors.len().saturating_sub(1) as f64;
    let step = |(at, color): (usize, &&str)| stop(color, percent(at as f64 * 100. / last));
    let stops: Vec<_> = colors.iter().enumerate().map(step).collect();
    obj! { kind: "linearGradient", angle: angle, stops: stops }
}
/// A gradient that goes out from the middle to the nearest side.
pub(super) fn radial(stops: Vec<F>) -> F {
    obj! { kind: "radialGradient", shape: "circle", extent: "closestSide", center: middle(), stops: stops }
}
/// The hues of a wheel, clockwise from the top, read from the probes `hue0`, `hue1` and so on.
pub(super) fn hues(f: &Facts, token: &str, id: &str, count: u8) -> Read<Vec<String>> {
    let hue = |at: u8| {
        let token = format!("{token}{}", char::from(b'A' + at));
        f.color(&token, id, &format!("hue{at}"))
    };
    (0..count).map(hue).collect()
}

fn id(variant: &str, size: &str) -> String {
    format!("color-button{variant}-{size}")
}
/// How far the rim of the plain well reaches in.
const RIM: f64 = 3.;
/// How far from the middle of the wheel its white reaches, in a well of any size.
const WHITE: i32 = 8;
fn faded() -> F {
    rule(["disabled"], obj! { opacity: 0.5 })
}
fn inherited(more: F) -> F {
    obj! { _: cover(), borderRadius: "inherit", _: more }
}

/// What a color that lets something through lies on: black and white, which meet in a line through
/// the middle that goes `across` points to the side for each up.
pub(super) fn see_through(across: f64) -> F {
    let half = |color: &str, start: f64, end: f64| obj! { color: color, start: percent(start), end: percent(end) };
    let angle = round(180. - (1. / across).atan() * 180. / std::f64::consts::PI);
    let stops = [half("#000000", 0., 50.), half("#ffffff", 50., 100.)];
    let paint = obj! { kind: "linearGradient", angle: angle, stops: stops };
    obj! {
        name: "under", source: "measured", only: ["accent:clear"],
        style: inherited(obj! { fillLayers: layers([paint]) }),
    }
}

/// The color that the application chose.
fn swatch(name: &str, condition: &str, across: f64, style: impl Fn(&str) -> Read<F>) -> Read<F> {
    let own = sized(style)?;
    let chosen = obj! { author: "accentColor", else: "#000000" };
    let color = inherited(obj! { background: chosen, border: 1, borderColor: "#0000001a" });
    Ok(obj! {
        name: format!("{name}-color"),
        source: "measured",
        only: [condition],
        style: obj! { position: "absolute", _: own.regular },
        when: arr![Each(own.entries), faded()],
        parts: [see_through(across), obj! { name: "color", source: "measured", style: color }],
    })
}

fn height(f: &Facts, size: &str) -> Read<f64> {
    Ok(f.frame(&id("", size))?.height)
}
fn corner(f: &Facts, size: &str) -> Read<f64> {
    Ok(nearest(number(
        f,
        &id(".expanded", size),
        "corner",
        "light",
    )?))
}

/// The button that opens the color panel.
fn opener(f: &Facts) -> Read<F> {
    let expanded = |size: &str| id(".expanded", size);
    let around = hues(f, "wellHue", &expanded("extraLarge"), 24)?;
    let white = radial(vec![stop("#ffffff", px(0)), stop("#ffffff00", px(WHITE))]);
    let own = sized(|size| Ok(obj! { width: height(f, size)?, borderRadius: corner(f, size)? }))?;
    let disc = sized(|size| {
        let (one, height) = (&expanded(size), height(f, size)?);
        let room = place(&f.probe(one, "room")?)?;
        let inset = nearest(room.x + room.width - (f.frame(one)?.width - height));
        let side = height - 2. * inset;
        Ok(obj! { width: side, height: side, borderRadius: side / 2. })
    })?;
    let regular = &expanded("regular");
    let disabled = f.color(
        "wellButtonDisabled",
        &format!("{regular}-disabled"),
        "button",
    )?;
    let painted = |name: &str, paint: F, when: Option<F>| {
        let style = inherited(obj! { fillLayers: layers([paint]) });
        let when = when.map(|one| arr![one]);
        obj! { name: name, source: "measured", style: style, when: when }
    };
    Ok(obj! {
        name: "button",
        source: "measured",
        only: ["variant:expanded"],
        style: obj! {
            position: "absolute", right: 0, top: 0, bottom: 0, alignItems: "center", justifyContent: "center",
            background: f.color("wellButton", regular, "button")?, _: own.regular,
        },
        when: arr![Each(own.entries), rule(["disabled"], obj! { background: disabled })],
        // The hues of a disabled well fade, the white over them does not.
        parts: [obj! {
            name: "wheel",
            source: "measured",
            style: obj! { position: "relative", _: disc.regular },
            when: disc.entries,
            parts: [painted("hues", fills::wheel(&around), Some(faded())), painted("white", white, None)],
        }],
    })
}

pub(super) fn color_well(f: &Facts) -> Read<F> {
    let whole = sized(|size| {
        let height = height(f, size)?;
        Ok(obj! { width: 2. * height, height: height, borderRadius: height / 2. })
    })?;
    let expanded = "variant:expanded";
    let wide = sized(|size| Ok(obj! { width: f.frame(&id(".expanded", size))?.width }))?;
    f.add_pair(
        "wellRim",
        &["#00000019".into(), "#ffffff19".into()],
        "measured",
    )?;
    let plain = "!variant:minimal|expanded";
    let rim = obj! {
        name: "rim", source: "measured", only: [plain], style: inherited(obj! { background: "$wellRim" }), when: [faded()],
    };
    let parts = [
        rim,
        swatch("plain", plain, 2., |size| {
            let corner = height(f, size)? / 2. - RIM;
            Ok(obj! { left: RIM, top: RIM, right: RIM, bottom: RIM, borderRadius: corner })
        })?,
        swatch("minimal", "variant:minimal", 1.5, |size| {
            Ok(obj! { left: 0, top: 0, right: 0, bottom: 0, borderRadius: height(f, size)? / 2. })
        })?,
        // A point stands between the color and the button.
        swatch("expanded", expanded, 1.5, |size| {
            let width = 2. * height(f, size)? - 1.;
            Ok(obj! { left: 0, top: 0, bottom: 0, width: width, borderRadius: corner(f, size)? })
        })?,
        opener(f)?,
    ];
    let when = arr![
        Each(whole.entries),
        rule([expanded], wide.regular.clone()),
        Each(wide.under(&[expanded])),
    ];
    let well = obj! {
        name: "well",
        source: "measured",
        style: obj! { position: "relative", shrink: 0, _: whole.regular },
        when: when,
        parts: parts,
    };
    Ok(obj! {
        source: "colorWell",
        open: [obj! { if: ["!accent:any"], what: "The chosen color unless the app gives one" }],
        root: obj! {
            name: "row",
            style: obj! { alignItems: "center", gap: 8, color: "$label" },
            parts: [words("label", "label"), well],
        },
    })
}
