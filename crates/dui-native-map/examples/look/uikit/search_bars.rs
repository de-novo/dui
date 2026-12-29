//! What a UISearchBar draws around its field: the lines at its edges, the fill of a dark or a tinted
//! bar, and the pictures that the application puts behind the bar, its field and its scope bar. Glass
//! that lies over one of them takes its colors from there.
use super::*;

const BAR: &str = "variant:bar";
/// A dark bar has a fill of its own, unless it is minimal; a picture takes its place.
const BLACK: [&str; 4] = [
    BAR,
    "has:dark",
    "!has:minimal",
    "!slot:bar-background|bar-tint",
];
/// The two ways in which the field stands over more than the window: what the application put there,
/// and the fill of a dark bar.
const GROUNDS: [&[&str]; 2] = [&[BAR, "slot:bar-background|bar-tint"], &BLACK];
const PICTURE: &str = "slot:field-background";
const WEIGHTS: [f64; 3] = [0.2126, 0.7152, 0.0722];

fn at(name: &str) -> String {
    format!("search-field.bar.{name}")
}
fn seen(f: &Facts, name: &str, probe: &str, scheme: &str) -> Read<[f64; 3]> {
    let color = f.seen(&at(name), probe, scheme)?.text();
    color
        .map(rgb)
        .ok_or_else(|| format!("{} has no {probe} in {scheme}", at(name)))
}
fn luminance(color: [f64; 3]) -> f64 {
    WEIGHTS[0] * color[0] + WEIGHTS[1] * color[1] + WEIGHTS[2] * color[2]
}

/// The glass as it changes the colors behind it: each channel becomes `own + channel × keep +
/// luminance × gray`. What it shows of the window and of two strong colors gives the three numbers:
/// gray stays gray, and the red of red and orange tell the color from its luminance.
struct Glass {
    own: f64,
    keep: f64,
    gray: f64,
}
fn glass_of(f: &Facts, scheme: &str) -> Read<Glass> {
    let through = |name: &str| {
        Ok::<_, String>((
            seen(f, name, "bar", scheme)?,
            seen(f, name, "fill", scheme)?,
        ))
    };
    let (dark, plain) = (through("dark")?, through("minimal")?);
    let strong = [through("tinted-opaque")?, through("background")?];
    let light = scheme == "light";
    // Over gray the channel is the luminance.
    let window = if light { rgb(&f.window()?[0]) } else { plain.0 };
    let both = (plain.1[0] - dark.1[0]) / (window[0] - dark.0[0]);
    let own = dark.1[0] - both * dark.0[0];
    // Red loses its green and blue to its luminance, which orange gives the green that light glass
    // still shows; dark glass shows the red of both.
    let channel = usize::from(light);
    let [first, second] = strong.map(|(behind, shown)| {
        let color = behind[channel];
        (shown[channel] - own - both * color) / (luminance(behind) - color)
    });
    let gray = (first + second) / 2.;
    Ok(Glass {
        own: own / 255.,
        keep: both - gray,
        gray,
    })
}

/// The same as a matrix over the colors behind the glass.
fn material(f: &Facts, scheme: &str) -> Read<F> {
    let Glass { own, keep, gray } = glass_of(f, scheme)?;
    let digits = |value: f64| rounded_to(value, 10_000.);
    let mut values = Vec::new();
    for channel in 0..3 {
        let weight =
            |one: usize| digits(WEIGHTS[one] * gray + if one == channel { keep } else { 0. });
        values.extend([weight(0), weight(1), weight(2), 0., digits(own)]);
    }
    values.extend([0., 0., 0., 1., 0.]);
    let blur = obj! { kind: "blur", radius: fills::dp(4.) };
    Ok(obj! { kind: "filters", operations: [blur, obj! { kind: "colorMatrix", values: values }] })
}
/// Glass over what the application put behind it, in place of its fill over the window: its style,
/// and what the dark scheme changes.
pub(super) fn over_ground(f: &Facts) -> Read<[F; 2]> {
    Ok([
        obj! { background: "#00000000", backdropBlur: material(f, "light")? },
        obj! { backdropBlur: material(f, "dark")? },
    ])
}

/// The black or the white that turns the color beside a line into that of the line.
fn line_color(f: &Facts, name: &str) -> Read<Pair> {
    let color = |scheme| {
        let (bar, line) = (seen(f, name, "bar", scheme)?, seen(f, name, "top", scheme)?);
        let from = bar[0].max(bar[1]).max(bar[2]);
        let to = line[bar.iter().position(|one| *one == from).unwrap_or(0)];
        Ok::<_, String>(if to < from {
            format!("#000000{}", marks::byte(255. * (1. - to / from)))
        } else {
            format!("#ffffff{}", marks::byte(255. * (to - from) / (255. - from)))
        })
    };
    Ok([color("light")?, color("dark")?])
}

/// How much of its tint a bar shows that lets the window through, from the white that red has there.
fn thin(f: &Facts) -> Read<f64> {
    let (through, opaque) = (
        seen(f, "tinted", "bar", "light")?[1],
        seen(f, "tinted-opaque", "bar", "light")?[1],
    );
    Ok(round(1. - (through - opaque) / rgb(&f.window()?[0])[1]))
}

/// The bar behind the field: what fills it, and a line at its top and at its bottom.
pub(super) fn bar_ground(f: &Facts, field: Rect) -> Read<F> {
    let height = f.frame(&at("default"))?.height;
    for (token, name) in [
        ("searchBarLine", "default"),
        ("searchBarLineBlack", "dark"),
        ("searchBarLineTint", "tinted-opaque"),
    ] {
        f.add_pair(token, &line_color(f, name)?, "measured")?;
    }
    let line = |name: &str, side: &str, only: Option<&str>| {
        obj! {
            name: name,
            only: arr![BAR, "!has:minimal", "!slot:bar-background", only],
            style: obj! { position: "absolute", left: 0, right: 0, [side]: 0, height: 0.5, background: "$searchBarLine" },
            when: [
                rule(BLACK, obj! { background: "$searchBarLineBlack" }),
                rule(["slot:bar-tint"], obj! { background: "$searchBarLineTint" }),
            ],
        }
    };
    let tint = obj! {
        name: "bar-tint",
        only: ["slot:bar-tint", "!slot:bar-background"],
        slot: "bar-tint",
        style: obj! { _: cover(), opacity: thin(f)? },
        when: [rule(["has:opaque"], obj! { opacity: 1 })],
    };
    Ok(obj! {
        name: "bar",
        only: [BAR],
        source: "measured",
        style: obj! { position: "absolute", left: -field.x, right: -field.x, top: round(0. - field.y), height: height },
        when: [rule(BLACK, obj! { background: f.color("searchBarBlack", &at("dark"), "bar")? })],
        parts: [
            tint,
            obj! { name: "bar-background", only: ["slot:bar-background"], slot: "bar-background", style: obj! { _: cover(), alignItems: "stretch" } },
            line("bar-top", "top", None),
            line("bar-bottom", "bottom", Some("!slot:scopes")),
        ],
    })
}

/// The field over such a bar: its glass is a part of its own, over the bar.
pub(super) struct Grounded {
    pub when: Vec<F>,
    pub parts: Vec<F>,
}
pub(super) fn grounded_field(f: &Facts, field: Rect, edge: &F) -> Read<Grounded> {
    let [style, dark] = over_ground(f)?;
    let bare = obj! { background: "#00000000", surfaceLighting: "none", surfaceRelief: "none", surfaceReflection: "none", boxShadow: "none" };
    let glass = |at: usize| {
        obj! {
            name: format!("glass-{}", at + 1),
            only: arr![Each(GROUNDS[at].to_vec()), format!("!{PICTURE}")],
            source: "measured",
            style: obj! { _: cover(), borderRadius: field.height / 2., _: edge, _: style },
            when: [rule(["scheme:dark"], dark.clone())],
        }
    };
    let picture = obj! { name: "field-background", only: [PICTURE], slot: "field-background", source: "measured", style: obj! { _: cover(), alignItems: "center" } };
    Ok(Grounded {
        when: [GROUNDS[0], GROUNDS[1], &[BAR, PICTURE]]
            .map(|conditions| rule(conditions.to_vec(), bare.clone()))
            .into(),
        // The picture is as wide as the field, at its own height.
        parts: vec![glass(0), glass(1), picture],
    })
}

/// The picture behind the scope bar, from the end of the bar down.
pub(super) fn scope_ground(f: &Facts, field: Rect) -> Read<F> {
    let top = f.frame(&at("default"))?.height;
    let height = round(f.frame(&at("scopes-background"))?.height - top);
    let style = obj! { position: "absolute", left: -field.x, right: -field.x, top: round(top - field.y), height: height, alignItems: "stretch" };
    Ok(
        obj! { name: "scopes-background", only: ["slot:scopes", "slot:scopes-background"], slot: "scopes-background", source: "measured", style: style },
    )
}

/// The color of the placeholder in a dark bar.
pub(super) fn dark_placeholder(f: &Facts) -> Read<F> {
    let own = label(f, &at("dark"), "Search")?.own;
    f.add(
        "searchPlaceholderBlack",
        obj! { _: own.at("color"), source: "search" },
    )?;
    Ok(rule(
        [BAR, "has:dark"],
        obj! { color: "$searchPlaceholderBlack" },
    ))
}

pub(super) fn open() -> [F; 3] {
    [
        obj! { if: [BAR, "has:dark", "slot:text"], what: "The color of the words in a dark search bar, which the UIKit host has not measured" },
        obj! { if: ["slot:scopes-background"], what: "The chosen scope over a picture: UIKit's capsule makes the strong colors behind it stronger; one see-through color is drawn" },
        obj! { if: [BAR], what: "An iPhone gives the bar 64 points and the field 44; the sizes of Mac Catalyst are drawn, whose pictures show the glass" },
    ]
}
