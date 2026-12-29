//! The bezels of a button: a flat fill around a title, or one of the shapes that the host measured.
use super::*;

/// The room of a bezel around its title: AppKit places a title on whole points, or above the
/// middle, and the rest of the room is on its other side.
pub(super) struct Room {
    pub height: f64,
    pub x: f64,
    pub top: f64,
    pub bottom: f64,
}
impl Room {
    pub fn of(f: &Facts, id: &str) -> Read<Self> {
        let (title, height) = (title(f, id)?, f.frame(id)?.height);
        let below = height - 2. * title.y - title.height;
        // Some bezels keep room inside the box of the title, which is wider there than in a push button.
        let size = id.rsplit('-').next().unwrap_or_default();
        let own = self::title(f, &format!("button-{size}"))?.width;
        let inside = ((title.width - own) / 2.).floor().max(0.);
        Ok(Self {
            height,
            x: round((cell_width(f, id)? - title.width) / 2.) + inside,
            top: (-below).max(0.),
            bottom: below.max(0.),
        })
    }
    pub fn style(&self) -> F {
        obj! { height: self.height, paddingX: self.x, paddingTop: self.top, paddingBottom: self.bottom }
    }
    /// How far the middle of a box stands from the middle of the room, in points.
    pub fn below_middle(&self, own: Rect, height: f64) -> f64 {
        round(own.y - self.top - (height - self.top - self.bottom - own.height) / 2.)
    }
}

/// A push button and the bezels that draw like it: a flat fill around a centered title.
pub(super) fn bezel(f: &Facts, kind: &str) -> Read<Sized> {
    sized(|size| {
        let id = &id(kind, size, &[]);
        Ok(obj! {
            _: Room::of(f, id)?.style(),
            borderRadius: number(f, id, "corner", "light")?,
            fontSize: font_size(f, id)?,
        })
    })
}

/// Bezels drawn as one filled shape, which the host measured whole.
const FILLED: [&str; 4] = ["circular", "help", "push-disclosure", "badge"];
const STATES: [(&str, &str); 2] = [("Pressed", "pressed"), ("Disabled", "disabled")];

/// The corner of a filled shape from the area it covers. A title lighter than the window also
/// leaves pixels uncovered, so the scheme that gives the smaller corner is the one to trust.
fn shape_radius(f: &Facts, id: &str) -> Read<f64> {
    let radius =
        |scheme| Ok::<_, String>(uncovered(&f.probe_in(id, "shape", scheme)?)?.max(0.).sqrt());
    Ok(round(radius("light")?.min(radius("dark")?)))
}

/// The states of a bezel that the host measured.
fn states_of(f: &Facts, kind: &str) -> Vec<(&'static str, &'static str)> {
    let has = |(_, state): &(&str, &str)| f.has(&id(kind, "regular", &[state]));
    STATES.into_iter().filter(has).collect()
}

/// The rules of one filled bezel variant: its size, corner and fills in each size and state the
/// host measured.
fn filled(f: &Facts, name: &str) -> Read<Vec<F>> {
    let kind = &format!("button.{name}");
    let regular = &id(kind, "regular", &[]);
    let variant: &str = &format!("variant:{name}");
    let token = camel(name);
    let title_of = f.of(regular)?.at("texts").string("title");
    let titled = title_of.is_some_and(|title| !title.is_empty());
    let own = sized(|size| {
        let id = &id(kind, size, &[]);
        let frame = f.frame(id)?;
        // AppKit draws the words of a badge in this font whatever font the button names: the room it
        // gives them fits no other, and stays the same in every size.
        let room = if titled {
            let room = round((cell_width(f, id)? - title(f, id)?.width) / 2.);
            obj! { paddingX: room, fontSize: 11, fontWeight: 600 }
        } else {
            obj! { width: frame.width, paddingX: 0 }
        };
        Ok(obj! { height: frame.height, _: room, borderRadius: shape_radius(f, id)? })
    })?;
    let fill = |suffix: &str, states: &[&str]| {
        let one = &id(kind, "regular", states);
        let background = f.color(&format!("{token}{suffix}"), one, "fill")?;
        let ink = titled
            .then(|| word_color(f, &format!("{token}Text{suffix}"), one, ""))
            .transpose()?;
        Ok::<_, String>(obj! { background: background, color: ink })
    };
    // The words of a badge pale in an inactive window, where a system color gives them too.
    let idle = titled
        .then(|| word_color(f, &format!("{token}TextIdle"), regular, "-inactive"))
        .transpose()?;
    let mut rules = vec![rule(
        [variant],
        obj! { _: &own.regular, _: fill("Fill", &[])? },
    )];
    rules.extend(own.under(&[variant]));
    for (suffix, state) in states_of(f, kind) {
        rules.push(rule([variant, state], fill(suffix, &[state])?));
    }
    rules.extend(idle.map(|ink| rule([variant, "inactive"], obj! { color: ink })));
    Ok(rules)
}
pub(super) fn filled_variants(f: &Facts) -> Read<Vec<F>> {
    let rules: Read<Vec<_>> = FILLED.into_iter().map(|name| filled(f, name)).collect();
    Ok(rules?.concat())
}

/// Bezels that draw a box inside their frame: an outline around a fill, read from the
/// picture's edges. A fill that is the window's own color is not drawn.
const OUTLINED: [&str; 2] = ["toolbar", "small-square"];

/// The corner of an outlined bezel, read from its fill in its own and its pressed picture:
/// a bezel whose own fill is the window's shows its corner only once pressed. A light
/// outline next to the fill leaves pixels half covered, so the smaller corner is the one to
/// trust.
fn outline_radius(f: &Facts, kind: &str, size: &str) -> Read<f64> {
    let mut least = f64::INFINITY;
    for one in [id(kind, size, &[]), id(kind, size, &["pressed"])] {
        for scheme in SCHEMES {
            if let Some(corner) = f.seen(&one, "corner", scheme)?.number() {
                least = least.min(corner);
            }
        }
    }
    if least.is_infinite() {
        return Err(format!("{kind}-{size} has no corner"));
    }
    Ok(round(least))
}

/// The box an outlined bezel draws, as one part: its inset from the frame on each side,
/// outline and fill in each state, and corner in each size.
pub(super) struct Outlined {
    pub root: Vec<F>,
    pub part: F,
}
fn outlined(f: &Facts, name: &str) -> Read<Outlined> {
    let kind = &format!("button.{name}");
    let regular = &id(kind, "regular", &[]);
    let variant: &str = &format!("variant:{name}");
    let token = camel(name);
    let window = facts::colors_of(f.colors.at("windowBackgroundColor"))?;
    let own = sized(|size| {
        let one = &id(kind, size, &[]);
        let inset = |side: &str| f.probe(one, &format!("{side}Edge"))?.n("inset");
        Ok(obj! {
            left: inset("left")?, top: inset("top")?, right: inset("right")?, bottom: inset("bottom")?,
            borderRadius: outline_radius(f, kind, size)?,
        })
    })?;
    // A state whose outline or fill shows as in the plain picture keeps the plain token.
    let seen = |one: &str, probe: &str| {
        let color = |scheme| {
            let value = f.probe_in(one, probe, scheme)?;
            let color = value.text().or(value.string("color")).map(str::to_owned);
            color.ok_or_else(|| format!("{one} has no color of {probe} in {scheme}"))
        };
        Ok::<_, String>([
            color("light")?,
            color("dark")?,
            color("light-inactive")?,
            color("dark-inactive")?,
        ])
    };
    let (own_edge, own_fill) = (seen(regular, "leftEdge")?, seen(regular, "fill")?);
    let paint = |suffix: &str, states: &[&str]| {
        let one = &id(kind, "regular", states);
        let (edge, fill) = (seen(one, "leftEdge")?, seen(one, "fill")?);
        let mut style = obj! {};
        if states.is_empty() {
            let width = f.probe(regular, "leftEdge")?.n("width")?;
            style = obj! { borderWidth: width, borderStyle: "solid" };
        }
        if fill[..2] != window && (states.is_empty() || fill != own_fill) {
            let color = f.color(&format!("{token}{suffix}Fill"), one, "fill")?;
            style.put("background", F::Text(color));
        }
        // An outline in the fill's own color, as a pressed toolbar bezel draws, is the fill.
        if states.is_empty() || edge != own_edge {
            let color = match style.field("background") {
                Some(own) if edge == fill => own.clone(),
                _ => F::Text(f.color_of(&format!("{token}{suffix}Edge"), one, "leftEdge")?),
            };
            style.put("borderColor", color);
        }
        Ok::<_, String>(style)
    };
    let room = sized(|size| Ok(Room::of(f, &id(kind, size, &[]))?.style()))?;
    let ink = |suffix: &str, states: &[&str]| {
        let one = id(kind, "regular", states);
        word_color(f, &format!("{token}Text{suffix}"), &one, "")
    };
    let mut root = vec![rule(
        [variant],
        obj! { _: &room.regular, background: "#00000000", color: ink("", &[])? },
    )];
    root.extend(room.under(&[variant]));
    let own_paint = paint("", &[])?;
    let mut when = own.entries;
    for (suffix, state) in states_of(f, kind) {
        root.push(rule(
            [variant, state],
            obj! { color: ink(suffix, &[state])? },
        ));
        let style = paint(suffix, &[state])?;
        if !style.pairs().is_empty() {
            when.push(rule([state], style));
        }
    }
    let part = obj! {
        name: "outline",
        source: "measured",
        only: [variant],
        style: obj! { position: "absolute", _: own.regular, _: own_paint },
        when: when,
    };
    Ok(Outlined { root, part })
}
pub(super) fn outlined_variants(f: &Facts) -> Read<Vec<Outlined>> {
    OUTLINED.into_iter().map(|name| outlined(f, name)).collect()
}

/// A button without a bezel: its title alone, in a color that the press deepens.
pub(super) fn bare_variant(f: &Facts) -> Read<Vec<F>> {
    let kind = "button.borderless";
    let variant = "variant:borderless";
    let own = sized(|size| Ok(Room::of(f, &id(kind, size, &[]))?.style()))?;
    let color = |suffix: &str, states: &[&str]| {
        let one = id(kind, "regular", states);
        let seen = word_color(f, &format!("borderless{suffix}Seen"), &one, "")?;
        Ok::<_, String>(obj! { color: like(f, &format!("borderless{suffix}"), &seen)? })
    };
    let mut rules = vec![rule(
        [variant],
        obj! { _: &own.regular, borderRadius: 0, background: "#00000000", _: color("Text", &[])? },
    )];
    rules.extend(own.under(&[variant]));
    // SwiftUI keeps no room around the words.
    rules.push(rule([variant, "has:close"], obj! { paddingX: 0 }));
    for (suffix, state) in STATES {
        rules.push(rule(
            [variant, state],
            color(&format!("Text{suffix}"), &[state])?,
        ));
    }
    Ok(rules)
}

/// The fill of a bordered button, which an application replaces; an inactive window draws the usual.
pub(super) fn bordered(f: &Facts) -> Read<Vec<F>> {
    let bezels = "!variant:accessory-bar|accessory-bar-plain";
    let mut rules = Vec::new();
    for (suffix, fill, ink, state) in [
        ("", "$buttonFill", "$controlText", None),
        (
            "Disabled",
            "$buttonDisabled",
            "$disabledControlText",
            Some("disabled"),
        ),
    ] {
        let own = obj! {
            background: like(f, &format!("borderedFill{suffix}"), fill)?,
            color: like(f, &format!("borderedInk{suffix}"), ink)?,
        };
        rules.push(rule(arr![bezels, state], own));
        rules.push(rule(
            arr![bezels, state, "inactive"],
            obj! { background: fill, color: ink },
        ));
    }
    Ok(rules)
}

/// The button styles of SwiftUI that AppKit has not, and those that look otherwise there.
pub(super) fn swift_buttons(f: &Facts) -> Read<Vec<F>> {
    let prominent = "button.bordered-prominent-swiftui-regular-disabled";
    let mut rules = vec![rule(
        ["variant:bordered-prominent", "disabled"],
        obj! {
            background: f.color("prominentFillDisabled", prominent, "fill")?,
            color: f.color("prominentInkDisabled", prominent, "ink")?,
        },
    )];
    let clear = "#00000000";
    for (name, token, usual) in [
        ("accessory-bar-plain", "accessoryBar", None),
        ("undecorated", "undecorated", Some("$controlText")),
        ("link", "link", Some("$link")),
    ] {
        let id = &format!("button.{name}-swiftui");
        let variant: &str = &format!("variant:{name}");
        let style = match usual {
            Some(ink) => obj! {
                height: f.frame(id)?.height, paddingX: 0, paddingTop: 0, paddingBottom: 0, borderRadius: 0, background: clear,
                color: ink,
            },
            None => obj! { background: clear, color: f.color("accessoryBarInk", id, "ink")? },
        };
        rules.push(rule([variant], style));
        let ink = f.color(
            &format!("{token}InkDisabled"),
            &format!("{id}-disabled"),
            "ink",
        )?;
        rules.push(rule(
            [variant, "disabled"],
            obj! { background: clear, color: ink },
        ));
    }
    Ok(rules)
}

/// Glass in a color of its own, as SwiftUI draws it.
fn glass_paint(f: &Facts, name: &str, id: &str) -> Read<F> {
    Ok(obj! {
        background: f.color(&format!("{name}Fill"), id, "fill")?,
        color: f.color(&format!("{name}Ink"), id, "ink")?,
        _: glass_edge(f, name, id, "fill", "rim")?,
    })
}
/// A glass button in a window without content behind it: a fill, the light along its edge and a
/// soft shadow, both of which an inactive window leaves out.
pub(super) fn glass_variant(f: &Facts) -> Read<Vec<F>> {
    let kind = "button.glass";
    let (glass, prominent) = ("variant:glass", "variant:prominent-glass");
    let variant = "variant:glass|prominent-glass";
    let own = sized(|size| {
        let one = &id(kind, size, &[]);
        Ok(obj! {
            height: f.frame(one)?.height,
            paddingX: round((cell_width(f, one)? - title(f, one)?.width) / 2.),
            // Pressed in an inactive window, the shape has no light or shadow around it.
            borderRadius: number(f, &id(kind, size, &["pressed"]), "corner", "dark-inactive")?,
        })
    })?;
    let wide = "button.glass-wide-regular";
    let shadow = cast_shadow(f, wide, 0., f.frame(wide)?.height)?;
    let paint = |suffix: &str, states: &[&str]| {
        let one = &id(kind, "regular", states);
        let color =
            |name: &str, probe: &str| f.color(&format!("glassButton{name}{suffix}"), one, probe);
        Ok::<_, String>(obj! {
            background: color("Fill", "fill")?, color: color("Text", "wordColor")?, boxShadow: &shadow,
            _: glass_edge(f, &format!("glassButton{suffix}"), one, "fill", "rim")?,
        })
    };
    let pale = f.color(
        "glassPaleInkDisabled",
        "button.glass-swiftui-regular-disabled",
        "ink",
    )?;
    let clear = "button.glass-clear-swiftui-regular";
    Ok(arr![
        rule([variant], obj! { _: &own.regular, _: paint("", &[])? }),
        Each(own.under(&[variant])),
        rule([glass, "pressed"], paint("Pressed", &["pressed"])?),
        rule(
            [prominent],
            glass_paint(
                f,
                "glassProminent",
                "button.prominent-glass-swiftui-regular"
            )?
        ),
        rule([variant, "disabled"], paint("Disabled", &["disabled"])?),
        rule([glass, "has:pale-text", "disabled"], obj! { color: &pale }),
        rule([prominent, "disabled"], obj! { color: &pale }),
        rule(
            [glass, "has:clear"],
            obj! { boxShadow: "none", _: glass_paint(f, "glassClear", clear)? }
        ),
        rule(
            [glass, "has:clear", "disabled"],
            glass_paint(f, "glassClearDisabled", &format!("{clear}-disabled"))?,
        ),
        rule([variant, "inactive"], obj! { boxShadow: "none" }),
    ]
    .items()
    .to_vec())
}
