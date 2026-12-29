//! Live measurement ordering for related facts, screen edges and controls.
//! Dispatch is synchronous so unresolved measurements keep their original error.
use super::*;

#[link(wasm_import_module = "objects")]
unsafe extern "C" {
    safe fn is_number(value: Js) -> bool;
}

struct Context {
    context: Js,
    rule: Js,
    read: Js,
    host: Js,
}
impl Context {
    fn first(&self) -> Js {
        at(self.read, 0)
    }
    fn last(&self) -> Js {
        at(self.read, length(self.read).saturating_sub(1))
    }
    fn path(&self) -> Js {
        self.rule.field("gives")
    }
    fn host(&self, key: &str, args: &[Js]) -> Outcome {
        call(self.host.field(key), args)
    }
    fn around(&self, key: &str, reason: &str) -> Outcome {
        self.lookup(self.rule.field(key), reason)
    }
    fn lookup(&self, key: Js, reason: &str) -> Outcome {
        call(self.context.field("around"), &[key, text(reason)])
    }
    fn optional(&self, key: &str) -> Outcome {
        self.host(
            "optional",
            &[self.context.field("around"), self.rule.field(key)],
        )
    }
    fn measure(&self, key: &str, reason: &str) -> Result<f64, Js> {
        scalar(self.around(key, reason)?, self.rule.field(key))
    }
    fn given(&self, key: &str) -> Outcome {
        call(self.context.field("given"), &[text(key)])
    }
    fn near(&self, key: &str) -> Outcome {
        call(self.context.field("near"), &[text(key)])
    }
    fn like(&self, args: &[Js]) -> Outcome {
        call(self.context.field("like"), args)
    }
    fn emit(&self, args: &[Js]) -> Outcome {
        self.like(args).map(gives)
    }
    fn source(&self) -> String {
        last_word(self.first().field("path"))
    }
    fn place(&self, name: &str, value: Js) -> Outcome {
        self.host("resolve", &[text(name), value])
    }
    fn defaults(&self, name: &str, value: Js) -> Outcome {
        self.host("defaults", &[text(name), value])
    }
}
fn last_word(v: Js) -> String {
    string_value(v)
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_owned()
}
fn scalar(value: Js, key: Js) -> Result<f64, Js> {
    number(value, key).map(as_f64)
}
fn as_f64(v: Js) -> f64 {
    as_number(v)
}
fn inner(v: Js) -> Js {
    or(v.field("value"), v)
}
fn length_value(v: Js) -> Js {
    object([("kind", text("length")), ("value", v), ("unit", text("dp"))])
}
fn model_arg(property: &str, value: Js) -> Js {
    object([(
        "model",
        object([("property", text(property)), ("value", value)]),
    )])
}
fn rows(values: Js) -> Js {
    object([("gives", values)])
}

#[unsafe(no_mangle)]
pub extern "C" fn measured_view() -> u32 {
    let c = Context {
        context: Js(2),
        rule: Js(2).field("rule"),
        read: Js(2).field("read"),
        host: Js(3),
    };
    let name = string_value(Js(1));
    result(match name.as_str() {
        "safeArea" | "viewLimits" | "keyboard" => insets(&c, &name),
        "selectionToolbar" => toolbar(&c),
        "pointedRect" | "shrunkText" | "cornerOffset" | "scaledCell" => apple(&c, &name),
        "chipPadding" | "searchBarWidth" | "touchSize" | "indicatorLine" | "focusLayer" => {
            defaults(&c, &name)
        }
        _ => paired(&c, &name),
    })
}
const EDGES: [&str; 4] = ["left", "top", "right", "bottom"];
fn length_of(v: Js) -> Js {
    if v == NONE || null(v) {
        numeric(0.)
    } else if is_number(v) {
        v
    } else {
        v.field("value")
    }
}
fn edges(v: Js, key: Js) -> Outcome {
    let out = fresh();
    let mut valid = true;
    for name in EDGES {
        let value = length_of(v.field(name));
        valid &= finite(value);
        set(out, text(name), value);
    }
    if valid {
        Ok(out)
    } else {
        Err(missing(&format!(
            "{} is not four lengths",
            string_value(key)
        )))
    }
}
fn insets(c: &Context, name: &str) -> Outcome {
    let rule = c.rule;
    if name == "safeArea" {
        if rule.yes("switch")
            && equal(
                call(c.context.field("given"), &[rule.field("switch")])?,
                boolean(false),
            )
        {
            return Ok(fresh());
        }
        let enabled = fresh();
        let names = or(rule.field("edges"), list(&EDGES.map(text)));
        for key in each(names) {
            set(enabled, key, call(c.context.field("given"), &[key])?)
        }
        let padding = edges(
            c.around("padding", "the safe area of the screen")?,
            rule.field("padding"),
        )?;
        let view = if equal(c.given("maintainBottomViewPadding")?, boolean(true)) {
            edges(
                c.around("viewPadding", "the safe area under the keyboard")?,
                rule.field("viewPadding"),
            )?
        } else {
            NONE
        };
        let min = edges(c.given("minimum")?, text("minimum"))?;
        let value = c.place(
            name,
            object([
                ("enabled", enabled),
                ("edges", rule.field("edges")),
                ("padding", padding),
                ("viewPadding", view),
                ("minimum", min),
            ]),
        )?;
        let extra = if rule.yes("on") {
            object([("on", rule.field("on"))])
        } else {
            fresh()
        };
        return c.emit(&[c.path(), value, extra]);
    }
    if name == "keyboard" {
        if equal(c.given(&c.source())?, boolean(false)) {
            return Ok(fresh());
        }
        let observed = edges(
            c.around("insets", "the height of the keyboard")?,
            rule.field("insets"),
        )?;
        return c.emit(&[c.path(), c.place(name, observed)?]);
    }
    let ratio = c.host(
        "measurement",
        &[c.around("ratio", "the pixels of the screen in one point")?],
    )?;
    let limits = array();
    for fact in each(c.read) {
        let v = fact.field("value");
        let value = if equal(v, text("infinity")) {
            v
        } else {
            c.host("measurement", &[length_of(v)])?
        };
        append(
            limits,
            object([("path", fact.field("path")), ("value", value)]),
        )
    }
    let sizes = c.place(name, object([("ratio", ratio), ("limits", limits)]))?;
    for key in sizes.fields() {
        let size = get(sizes, key);
        if size.yes("unit") && is_string(size.field("value")) {
            set(size, text("value"), numeric(as_number(size.field("value"))))
        }
    }
    c.emit(&[c.path(), sizes])
}
fn toolbar(c: &Context) -> Outcome {
    let size = |key: &str, why: &str| -> Outcome {
        let v = c.around(key, why)?;
        let k = c.rule.field(key);
        Ok(object([
            ("width", number(v.field("width"), k)?),
            ("height", number(v.field("height"), k)?),
        ]))
    };
    let area = size("area", "the size of the area for the toolbar")?;
    let safe = if c.rule.yes("padding") {
        c.around("padding", "the safe area of the screen")?
    } else {
        NONE
    };
    let keyboard = if c.rule.yes("keyboard") {
        c.around("keyboard", "the height of the keyboard")?
    } else {
        NONE
    };
    let edge = |v: Js, key: &str| number(or(v.field(key), numeric(0.)), text(key));
    let top = edge(safe, "top")?;
    let sides = |key: &str| {
        if c.rule.field("arrow") == NONE {
            Ok(NONE)
        } else {
            edge(safe, key)
        }
    };
    let left = sides("left")?;
    let right = sides("right")?;
    let bottom = edge(keyboard, "bottom")?;
    let own = size("toolbar", "the size of the toolbar")?;
    let both = c.given("anchors")?;
    let (first, second) = if truth(both) {
        let primary = both.field("primaryAnchor");
        (primary, or(both.field("secondaryAnchor"), primary))
    } else {
        let one = c.given("anchor")?;
        if truth(one) {
            (one, one)
        } else {
            (c.given("anchorAbove")?, c.given("anchorBelow")?)
        }
    };
    let point = |v: Js| {
        if !is_object(v) {
            return NONE;
        }
        let coord = |key: &str, other: &str| {
            let x = v.field(key);
            if x == NONE || null(x) {
                v.field(other)
            } else {
                x
            }
        };
        object([("x", coord("dx", "x")), ("y", coord("dy", "y"))])
    };
    let input = object([
        ("rule", c.rule),
        ("area", area),
        ("top", top),
        ("left", left),
        ("right", right),
        ("bottom", bottom),
        ("own", own),
        ("first", point(first)),
    ]);
    let display = || c.host("display", &[text("selectionToolbar"), input]);
    let mut plan = display()?;
    if plan.yes("needSecond") {
        set(
            input,
            text("second"),
            or(point(second), c.host.field("absent")),
        );
        plan = display()?
    }
    c.host("placed", &[plan, c.context.field("like")])
}

fn paired(c: &Context, name: &str) -> Outcome {
    let facts = c.context.field("facts");
    let rule = c.rule;
    let scale = || scalar(or(c.near("scale")?, numeric(1.)), text("scale"));
    let unit = || object([("unit", text("dp"))]);
    let down = || object([("yAxis", text("down"))]);
    match name {
        "clipMode" => {
            let mode = last_word(c.last().field("value"));
            let names: Vec<_> = each(rule.field("clips")).map(string_value).collect();
            let clips = array();
            for f in each(facts) {
                let path = string_value(f.field("path"));
                if names.iter().any(|k| path.ends_with(&format!(".{k}"))) {
                    append(clips, f)
                }
            }
            if length(clips) == 0 && !rule.yes("usual") {
                return Err(missing(&format!(
                    "It turns the clip of the widget on or off, and the facts do not include its {}",
                    names.join(" or ")
                )));
            }
            if mode == "none" {
                return Ok(object([(
                    "change",
                    c.host("drop", &[clips, boolean(true)])?,
                )]));
            }
            if length(clips) > 0 {
                return Ok(rows(array()));
            }
            Ok(gives(spread(
                c.first(),
                object([("path", rule.field("usual")), ("value", text(&mode))]),
            )))
        }
        "textScale" => {
            if !equal(c.given(&c.source())?, boolean(true)) {
                return Ok(fresh());
            }
            let factor = c.around("factor", "the text size of the system")?;
            if !finite(factor) {
                return Err(missing(&format!(
                    "{} is not one factor",
                    string_value(rule.field("factor"))
                )));
            }
            let sized = each(facts)
                .rev()
                .find(|f| equal(f.field("path"), rule.field("size")));
            let size = sized.map_or_else(|| rule.field("usual"), |f| inner(f.field("value")));
            let row = c.like(&[
                rule.field("size"),
                numeric(as_number(size) * as_number(factor)),
                unit(),
            ])?;
            Ok(object([
                ("gives", list(&[row])),
                (
                    "change",
                    c.host("drop", &[list(&[sized.unwrap_or(NONE)]), boolean(false)])?,
                ),
            ]))
        }
        "imageCenter" => {
            let rect = c.given("centerSlice")?;
            if null(rect) {
                return Ok(fresh());
            }
            if own(rect, text("width")) {
                return Ok(gives(spread(
                    c.first(),
                    object([("path", c.path()), ("yAxis", text("down"))]),
                )));
            }
            let scale = scale()?;
            let width = c.measure("width", "the pixel size of the image")?;
            let height = c.measure("height", "the pixel size of the image")?;
            let coord = |k: &str| scalar(rect.field(k), text(k)).map(|v| v * scale);
            let (left, top, right, bottom) = (
                coord("left")?,
                coord("top")?,
                coord("right")?,
                coord("bottom")?,
            );
            let box_value = object([
                ("x", numeric(left / width)),
                ("y", numeric(top / height)),
                ("width", numeric((right - left) / width)),
                ("height", numeric((bottom - top) / height)),
            ]);
            c.emit(&[c.path(), box_value, down()])
        }
        "decodedSize" => {
            let sizes = [c.given("width")?, c.given("height")?];
            let scale = scale()?;
            let pixels = |key: &str| -> Result<f64, Js> {
                let k = rule.field("image").field(key);
                scalar(c.lookup(k, "the pixel size of the image")?, k)
            };
            let open = [c.near("width")? == NONE, c.near("height")? == NONE];
            let out = array();
            let sides = ["width", "height"];
            for i in 0..2 {
                if !open[i] {
                    continue;
                }
                let v = sizes[i];
                let size = if v == NONE || null(v) {
                    as_number(sizes[1 - i]) / pixels(sides[1 - i])? * pixels(sides[i])?
                } else {
                    as_number(v)
                };
                append(
                    out,
                    c.like(&[c.path().field(sides[i]), numeric(size / scale), unit()])?,
                )
            }
            Ok(rows(out))
        }
        "boxInLine" => {
            let f = c.first();
            let path = f.field("path");
            if !f.is("value", "belowBaseline") {
                return c.emit(&[path, f.field("value")]);
            }
            let mut h = c.near("height")?;
            if h == NONE || null(h) {
                h = c.near("size")?.field("height")
            }
            if h == NONE {
                return Err(missing(
                    "It hangs the box under the baseline, and the facts do not include the height of the box",
                ));
            }
            c.emit(&[
                path,
                numeric(-scalar(h, text("height"))?),
                object([("unit", rule.field("unit"))]),
            ])
        }
        "lineOfFont" => {
            let f = c.first();
            let v = f.field("value");
            if null(v) || equal(v, numeric(1.)) || f.field("unit") != NONE {
                return Ok(rows(c.read));
            }
            let size = c.near("fontSize")?;
            if size == NONE {
                return Err(missing(
                    "It multiplies the underline of the font, and the facts do not include fontSize",
                ));
            }
            let share = c.measure(
                "font",
                "the underline thickness of the font, as a share of its size",
            )?;
            let path = f.field("path");
            c.emit(&[
                path,
                numeric(scalar(v, path)? * share * scalar(size, text("fontSize"))?),
                unit(),
            ])
        }
        "eachRow" => Ok(rows(c.host(
            "eachRow",
            &[c.first().field("value"), rule, c.context.field("like")],
        )?)),
        _ => Err(missing("Unknown paired observation")),
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn measured_row() -> u32 {
    let (row, index, rule, like) = (Js(1), Js(2), Js(3), Js(4));
    let output = array();
    if equal(row, NONE) || null(row) {
        return output.0;
    }
    let entries: Vec<_> = row.fields().map(|key| (key, get(row, key))).collect();
    for (key, item) in entries {
        let path = text(&format!(
            "{}.{}",
            string_value(rule.field("gives")),
            string_value(key)
        ));
        let on = text(&format!("row-{}", as_number(index) as u64 + 1));
        match call(like, &[path, inner(item), object([("on", on)])]) {
            Ok(v) => append(output, v),
            Err(e) => return e.0,
        }
    }
    output.0
}
#[unsafe(no_mangle)]
pub extern "C" fn measured_drop() -> u32 {
    let (facts, clear, fact) = (Js(1), Js(2), Js(3));
    if !each(facts).any(|v| equal(v, fact)) {
        return fact.0;
    }
    let out = copy(fact);
    if truth(clear) {
        set(out, text("value"), NONE)
    }
    set(out, text("dropped"), boolean(true));
    out.0
}

fn apple(c: &Context, name: &str) -> Outcome {
    let value = c.last().field("value");
    let rule = c.rule;
    let length = |key: &str, v: Js| c.like(&[text("model"), NONE, model_arg(key, length_value(v))]);
    match name {
        "pointedRect" => {
            let rect = inner(value);
            let side = |k: &str| scalar(rect.field(k), rule.field("what"));
            let (x, y, w, h) = (side("x")?, side("y")?, side("width")?, side("height")?);
            let bounds = c.around("bounds", "the size of the view that the popover points at")?;
            let top = if equal(
                c.around("flipped", "which way the y axis of that view runs")?,
                boolean(true),
            ) {
                y
            } else {
                scalar(strict_get(bounds, text("height")), rule.field("bounds"))? - y - h
            };
            let coords = if w == 0. || h == 0. {
                [
                    numeric(0.),
                    numeric(0.),
                    strict_get(bounds, text("width")),
                    bounds.field("height"),
                ]
            } else {
                [numeric(x), numeric(top), numeric(w), numeric(h)]
            };
            let out = array();
            let emit = |k: &str, v: Js| -> Outcome {
                let extra = object([
                    ("on", rule.field("on")),
                    ("model", object([("property", text(k)), ("value", v)])),
                ]);
                c.like(&[text("model"), NONE, extra])
            };
            append(
                out,
                emit(
                    "position",
                    object([("kind", text("keyword")), ("value", text("absolute"))]),
                )?,
            );
            for (key, v) in ["left", "top", "width", "height"].into_iter().zip(coords) {
                append(out, emit(key, length_value(v))?)
            }
            Ok(rows(out))
        }
        "shrunkText" => {
            let least = scalar(inner(value), rule.field("what"))?;
            if least == 0. {
                return Ok(fresh());
            }
            let scale = c.measure("scale", "the scale that the text took in its rectangle")?;
            let size = c.measure("size", "the size of the font")?;
            if scale < least && least <= 1. {
                return Err(missing("The scale is below the least one"));
            }
            Ok(gives(length("fontSize", numeric(size * scale))?))
        }
        "cornerOffset" => {
            let edges = value.field("_");
            let fit = value.field("sizeToFit");
            let corners = c.around(
                "corners",
                "how far the corners of the window reach into the view",
            )?;
            let room = c.host("clear", &[corners, edges])?;
            if !truth(room) {
                return Err(missing(
                    "The corners of the window or the edges are not known",
                ));
            }
            let dp = |v| object([("value", v), ("unit", text("dp"))]);
            if equal(inner(fit), boolean(true)) {
                let insets = fresh();
                for key in room.fields() {
                    set(insets, key, dp(get(room, key)))
                }
                return c.emit(&[rule.field("fits"), object([("insets", wrap(insets))])]);
            }
            let rtl = equal(c.optional("direction")?, text("rightToLeft"));
            let offset = |a: &str, b: &str| {
                if room.yes(a) {
                    as_number(room.field(a))
                } else {
                    -as_number(room.field(b))
                }
            };
            let x = offset("leading", "trailing");
            let point = object([
                ("x", dp(numeric(if rtl { -x } else { x }))),
                ("y", dp(numeric(offset("top", "bottom")))),
            ]);
            c.emit(&[rule.field("moves"), point])
        }
        "scaledCell" => {
            let scaling = last_word(inner(value));
            let shrink = rule.field("shrinks").field(&scaling);
            if null(shrink) {
                return Ok(fresh());
            }
            let cell = c.around("cell", "the size of the attachment")?;
            if shrink == NONE {
                return Err(missing(&format!("The scaling {scaling} is not known")));
            }
            let pad = or(c.optional("padding")?, rule.field("usualPadding"));
            let width = scalar(
                c.around("room", "the width of the text container")?
                    .field("width"),
                rule.field("room"),
            )?;
            let fraction = (width - 2. * as_number(pad))
                / scalar(strict_get(cell, text("width")), rule.field("cell"))?;
            let share = if fraction > 1. { 1. } else { fraction };
            let width = numeric(as_number(cell.field("width")) * share);
            let height = numeric(
                as_number(cell.field("height"))
                    * if equal(shrink, text("both")) {
                        share
                    } else {
                        1.
                    },
            );
            Ok(rows(list(&[
                length("width", width)?,
                length("height", height)?,
            ])))
        }
        _ => Err(missing("Unknown anchor")),
    }
}

fn defaults(c: &Context, name: &str) -> Outcome {
    let rule = c.rule;
    let channels = |v| c.host("channels", &[v]);
    let dp = || object([("unit", text("dp"))]);
    match name {
        "chipPadding" => {
            let v = c.last().field("value");
            let flags = object([
                ("avatar", boolean(v.yes("hasAvatar"))),
                ("leading", boolean(v.yes("hasLeadingIcon"))),
                ("trailing", boolean(v.yes("hasTrailingIcon"))),
            ]);
            c.emit(&[c.path(), c.defaults("chip", flags)?])
        }
        "searchBarWidth" => {
            let fact = c.last();
            if string_value(fact.field("path")).ends_with(".Bounded") {
                return c.emit(&[c.path().field("within"), c.defaults("bounded", fresh())?]);
            }
            let room = c.measure("room", "the room between the buttons of the bar")?;
            let mut most = fact.field("value").field("maxWidth");
            if most != NONE {
                most = number(most, text("maxWidth"))?
            }
            let width = c.defaults("search", object([("room", numeric(room)), ("most", most)]))?;
            c.emit(&[c.path().field("width"), width, dp()])
        }
        "touchSize" => {
            if equal(
                c.given("LocalMinimumInteractiveComponentEnforcement")?,
                boolean(false),
            ) || !equal(c.given("minimumInteractiveComponentSize")?, boolean(true))
            {
                return Ok(fresh());
            }
            let size = match c.measure("gives", "the least size to touch") {
                Ok(v) => numeric(v),
                Err(e) if e.yes("missing") || truth(c.host("isMissing", &[e.field("error")])?) => {
                    NONE
                }
                Err(e) => return Err(e),
            };
            let width = c.defaults("touch", object([("size", size)]))?;
            c.emit(&[c.path(), width, dp()])
        }
        "indicatorLine" => {
            let value = c.last().field("value");
            let enabled = boolean(value.field("enabled") == NONE || value.yes("enabled"));
            let field = object([
                ("enabled", enabled),
                ("invalid", boolean(value.yes("isError"))),
                ("shaped", boolean(value.yes("textFieldShape"))),
            ]);
            let mut plan = c.defaults("role", field)?;
            if plan.yes("askFocus") {
                let focus = c.around("focus", "whether the field has the focus")?;
                set(field, text("focused"), boolean(equal(focus, boolean(true))));
                plan = c.defaults("role", field)?;
            }
            let role = plan.field("role");
            let name = string_value(role);
            let key = text(&format!("{}.{name}", string_value(rule.field("colors"))));
            let color = c.lookup(key, &format!("the {name} color of the theme"))?;
            let width = number(
                or(get(value, plan.field("key")), plan.field("thickness")),
                text("the thickness of the line"),
            )?;
            let line = c.defaults(
                "indicator",
                object([
                    ("role", role),
                    ("color", channels(color)?),
                    ("enabled", enabled),
                    ("width", width),
                ]),
            )?;
            if !truth(line) {
                return Ok(rows(array()));
            }
            c.emit(&[text("model"), NONE, model_arg("boxShadow", line)])
        }
        "focusLayer" => {
            if !equal(
                c.around("focus", "whether the element has the focus")?,
                boolean(true),
            ) {
                return Ok(fresh());
            }
            let color = channels(c.around("content", "the color of the content")?)?;
            let value = c.defaults(
                "focus",
                object([("color", color), ("role", rule.field("content"))]),
            )?;
            let extra = spread(
                object([("on", text("stateLayer"))]),
                model_arg("background", value),
            );
            c.emit(&[text("model"), NONE, extra])
        }
        _ => Err(missing("Unknown default")),
    }
}
