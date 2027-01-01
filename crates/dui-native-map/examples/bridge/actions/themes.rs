//! Resolve the schemes, copies, token fallbacks and colors that each design
//! supplies. The look tables and SDK class names belong to the host.
use super::*;

/// `Object.values`.
fn members(v: Js) -> Js {
    let out = array();
    for key in v.fields() {
        append(out, get(v, key))
    }
    out
}

/// Unknown SDK brightness arguments can be objects or non-finite numbers.
/// Preserve them by identity, even when a wire response is cached.
struct Schemes(Js);
impl Schemes {
    fn new() -> Self {
        Self(array())
    }
    fn hold(&self, value: Js) -> Js {
        if absent(value) || is_string(value) {
            return value;
        }
        let known = entries(self.0).position(|v| equal(v, value));
        let index = known.unwrap_or_else(|| {
            append(self.0, value);
            length(self.0) as usize - 1
        });
        let incomparable = is_number(value) && as_number(value).is_nan();
        object([
            ("ref", numeric(index as f64)),
            ("incomparable", boolean(incomparable)),
        ])
    }
    fn restore(&self, value: Js) -> Js {
        let index = value.field("ref");
        if index == NONE {
            fallback(value, || NONE)
        } else {
            get(self.0, index)
        }
    }
    fn observe(&self, item: Js) -> Js {
        if truth(item) {
            write(item, "scheme", self.hold(item.field("scheme")))
        } else {
            item
        }
    }
    fn observe_all(&self, items: Js) -> Outcome {
        mapped(items, |_, item| Ok(self.observe(item)))
    }
    fn looks(&self, items: Js) -> Outcome {
        mapped(items, |_, item| {
            Ok(object([
                ("scheme", self.restore(item.field("scheme"))),
                ("colors", item.field("colors")),
            ]))
        })
    }
}
/// The rules of every platform.
fn platforms() -> Outcome {
    Ok(builtins::data("rules/input/theme-colors.v1.json")?.field("platforms"))
}
fn platform_rules(platform: Js) -> Outcome {
    Ok(member(platforms()?, platform))
}
/// The rules for a companion theme. `first` is the member read first.
fn beside(platform: Js, first: &str) -> Outcome {
    let rules = required(get(platforms()?, platform), text("beside"))?;
    if absent(rules) {
        return Err(unreadable(&format!(
            "Cannot destructure property '{first}' of 'platforms[platform].beside' as it is {}.",
            string_value(js_string(rules)),
        )));
    }
    Ok(rules)
}
fn select(theme: Js, names: Js) -> Outcome {
    let out = fresh();
    for name in entries(names) {
        define(out, name, required(theme, name)?)
    }
    Ok(out)
}
fn tokens(look: Js, names: Js, constants: Js) -> Outcome {
    palette::run(text("schemes"), look, names, constants)
}
fn colors(platform: Js, theme: Js, kind: Js, around: Js) -> Outcome {
    let rules = platform_rules(platform)?;
    if !truth(rules) || !truth(theme) {
        return Ok(NONE);
    }
    let source = get(theme, rules.field("scheme"));
    let seed = get(theme, rules.field("seed"));
    let refs = Schemes::new();
    let made = valid_node(source);
    let args = if made {
        source.field("arguments")
    } else {
        NONE
    };
    let around = refs.observe(around);
    let brightness = refs.hold(get(theme, rules.field("brightness")));
    let own = select(theme, fallback(rules.field("own"), array))?;
    let name = if made {
        catalog::name_in(platform, source.field("type"), rules.field("makes"))?
    } else {
        NONE
    };
    let args = if truth(args) {
        write(args, "brightness", refs.hold(args.field("brightness")))
    } else {
        args
    };
    let result = resolved(
        text("palette"),
        object([
            ("platform", platform),
            ("type", kind),
            ("around", around),
            ("brightness", brightness),
            ("own", own),
            ("kind", name),
            ("args", args),
            ("seed", seed),
            ("useSeed", boolean(truth(seed))),
        ]),
    )?;
    let read = mapped(result.field("read"), |_, key| Ok(fallback(key, || NONE)))?;
    Ok(object([
        ("scheme", refs.restore(result.field("scheme"))),
        ("colors", result.field("colors")),
        ("read", read),
    ]))
}
fn companion(platform: Js, data: Js, around: Js, defaults: Js) -> Outcome {
    let refs = Schemes::new();
    let rules = beside(platform, "names")?;
    let names = list(&[text("brightness")]);
    extend(names, keys(required(rules, text("names"))?));
    let theme = select(data, names)?;
    let brightness = theme.field("brightness");
    let brightness = if truth(brightness) { brightness } else { NONE };
    set(theme, text("brightness"), refs.hold(brightness));
    let constants = tokens(
        rules.field("look"),
        members(theme),
        rules.field("constants"),
    )?;
    let around = if absent(around) {
        NONE
    } else {
        refs.observe_all(around)?
    };
    let result = resolved(
        text(if truth(defaults) { "inside" } else { "beside" }),
        object([
            ("platform", platform),
            ("around", around),
            ("theme", theme),
            ("constants", constants),
            ("defaults", defaults),
        ]),
    )?;
    Ok(object([
        ("looks", refs.looks(result.field("looks"))?),
        ("read", result.field("read")),
    ]))
}
fn inside(platform: Js, theme: Js, around: Js) -> Outcome {
    let rules = get(platforms()?, platform).field("beside").field("inside");
    let argument = rules.field("argument");
    if !truth(argument) {
        return Ok(NONE);
    }
    let own = required(theme, argument)?;
    let data = if valid_node(own) {
        fallback(own.field("arguments"), fresh)
    } else {
        fresh()
    };
    let defaults = tokens(rules.field("look"), members(rules.field("takes")), NONE)?;
    let result = companion(platform, data, around, defaults)?;
    let unread = unread(data, result.field("read"));
    Ok(object([
        ("theme", data),
        ("looks", result.field("looks")),
        ("unread", unread),
        ("argument", argument),
    ]))
}
fn outside(platform: Js, theme: Js, around: Js) -> Outcome {
    let rules = beside(platform, "look")?;
    let outside = required(rules, text("outside"))?;
    let names = list(&[required(outside, text("seed"))?]);
    extend(names, members(outside.field("takes")));
    let defaults = tokens(rules.field("look"), names, NONE)?;
    let refs = Schemes::new();
    required(around, text("map"))?;
    let around = refs.observe_all(around)?;
    let result = resolved(
        text("outside"),
        object([
            ("platform", platform),
            ("around", around),
            ("brightness", refs.hold(theme.field("brightness"))),
            ("defaults", defaults),
        ]),
    )?;
    refs.looks(result)
}
fn pairs(themes: Js) -> Outcome {
    let rows = mapped(themes, |_, theme| {
        Ok(object([
            ("scheme", js_string(theme.field("scheme"))),
            ("colors", theme.field("colors")),
        ]))
    })?;
    resolved(text("pair"), rows)
}
fn seeded(platform: Js, seed: Js) -> Outcome {
    let request = object([("platform", platform), ("seed", seed)]);
    let colors = resolved(text("seed"), request)?;
    if truth(colors) {
        return Ok(colors);
    }
    // An invalid direct seed cannot supply a required following token.
    let follows = required(get(platforms()?, platform), text("follows"))?;
    let token = if absent(follows) {
        NONE
    } else {
        at(members(follows), 0)
    };
    if truth(token) {
        required(NONE, token)?;
    }
    Ok(fallback(colors, fresh))
}
fn look(platform: Js) -> Outcome {
    Ok(platform_rules(platform)?.field("beside").field("look"))
}
/// The colors of a theme as live functions, for the walk through a tree.
pub(super) fn readers(platform: Js) -> Outcome {
    let bound = |op: &str| builtins::bound(&format!("themes.{op}"), &[platform]);
    Ok(object([
        ("look", look(platform)?),
        ("of", bound("colors")),
        ("beside", bound("beside")),
        ("inside", bound("inside")),
        ("outside", bound("outside")),
    ]))
}
/// The theme beside the one around when it is for the look of the control.
fn source(control: Js, around: Js) -> Js {
    let beside = around.field("beside");
    if equal(beside.field("look"), control.field("look")) {
        beside
    } else {
        around
    }
}
fn themed_control(control: Js, theme: Js, names: Js) -> Js {
    let scheme = fallback(control.field("scheme"), || theme.field("scheme"));
    let result = copy(control);
    if truth(scheme) {
        set(result, text("scheme"), scheme)
    }
    if length(names) > 0 {
        let selected = fresh();
        let colors = theme.field("colors");
        for name in entries(names) {
            set(selected, name, get(colors, name))
        }
        set(result, text("colors"), selected);
    }
    result
}
/// The members of a theme that nothing read.
fn unread(data: Js, read: Js) -> Js {
    let unread = array();
    for key in data.fields() {
        if !entries(read).any(|used| equal(key, used)) {
            append(unread, key)
        }
    }
    unread
}
/// A control with the colors of the theme around it.
pub(super) fn applied(control: Js, around: Js) -> Outcome {
    let theme = source(control, around);
    if !truth(theme) {
        return Ok(control);
    }
    let variant = fallback(control.field("variant"), builtins::nil);
    let (look, kind) = (control.field("look"), control.field("kind"));
    let used = palette::run(text("tokens"), look, kind, variant)?;
    let request = object([
        ("keys", keys(theme.field("colors"))),
        (
            "used",
            builtins::items(used, "source is not iterable", None)?,
        ),
    ]);
    let names = resolved(text("used"), request)?;
    Ok(themed_control(control, theme, names))
}
pub(super) fn apply(op: &str, [a, b, c, d, _]: [Js; 5]) -> Outcome {
    match op {
        "colors" => colors(a, b, c, d),
        "beside" => companion(a, b, c, NONE),
        "inside" => inside(a, b, c),
        "outside" => outside(a, b, c),
        "readers" => readers(a),
        "tree" => super::super::themes::themed(a, fallback(b, fresh), fallback(c, fresh)),
        "pairs" => pairs(a),
        "seed" => seeded(a, b),
        "apply" => applied(a, b),
        _ => Err(unknown(op)),
    }
}
