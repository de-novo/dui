//! Cases of a platform host that set style values in the toolkit's own way, instead of drawing
//! one control of a look. Their models come from the converters of the native inputs, so a
//! picture that is equal proves the value and its conversion.
use super::{
    Result,
    content::{declare, from, keyword, length, literal, location, number, px, text_node},
    json::{Json, obj},
    native::{Native, call, missing, reply},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{fs, path::PathBuf};

const NAMES: &str = "http://schemas.android.com/apk/res/android ";

pub fn image_source(bytes: &[u8]) -> Json {
    literal(format!("data:image/png;base64,{}", STANDARD.encode(bytes)))
}

/// The models of the cases, from the converters and the resources of the repository.
pub struct Styles<'a> {
    pub repo: &'a std::path::Path,
    pub native: &'a Native<'a>,
    pub dimensions: fn(&[u8]) -> Result<(usize, usize)>,
}

impl Styles<'_> {
    fn app(&self, name: &str) -> PathBuf {
        let app = self.repo.join("scripts/platforms/android-host/app/res");
        app.join(name)
    }

    fn layout(&self, one: &Json) -> Result<String> {
        let source = one["source"].str().ok_or("a layout without a file")?;
        Ok(fs::read_to_string(self.app("layout").join(source))?)
    }

    /// A picture of the hosts, as the properties of an image.
    fn image(&self, name: &str) -> Result<Json> {
        let bytes = fs::read(self.app("drawable-nodpi").join(name))?;
        let (width, height) = (self.dimensions)(&bytes)?;
        Ok(obj! {
            "tag" => "img",
            "props" => obj! {
                "intrinsicWidth" => literal(width),
                "intrinsicHeight" => literal(height),
                "src" => image_source(&bytes),
            },
        })
    }

    /// The model of a layout of the Android host's application, whose file the case names.
    pub fn android_tree(&self, one: &Json, scheme: &str, density: Option<f64>) -> Result<Json> {
        let resources = call("androidResources", [self.app("").display().to_string()]);
        let options = obj! {
            "direction" => "ltr", "resources" => reply(0), "density" => density,
        };
        let args = Json::Arr(vec!["host".into(), self.layout(one)?.into(), options]);
        let calls = vec![resources, call("androidLayout", args)];
        let replies = self.native.batch(calls)?;
        let elements = replies.get(1).ok_or("a layout without elements")?;
        self.tree_of(elements.items(), scheme, &one["states"])
    }

    /// The tree of the elements that a converter gave as a list with the place of each parent.
    pub fn tree_of(&self, elements: &[Json], scheme: &str, states: &Json) -> Result<Json> {
        let mut nodes = Vec::new();
        for (at, one) in elements.iter().enumerate() {
            // An edge constraint names its neighbour by the id that the layout gives it.
            let given = one["attributes"][format!("{NAMES}id").as_str()].str();
            let id = given.map_or_else(
                || format!("layout.{at}"),
                |id| {
                    id.strip_prefix("@+id/")
                        .or_else(|| id.strip_prefix("@id/"))
                        .unwrap_or(id)
                        .to_owned()
                },
            );
            let source = one["attributes"][format!("{NAMES}src").as_str()].str();
            let picture = source
                .filter(|_| one["tag"].is("ImageView"))
                .and_then(|name| name.strip_prefix("@drawable/"))
                .filter(|name| {
                    !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                });
            let mut node = obj! { "kind" => "element", "id" => id.as_str() };
            // The picture that a view of the application shows is an image with its bytes.
            node.extend(&match picture {
                Some(name) => self.image(&format!("{name}.png"))?,
                None => obj! { "tag" => &one["tag"] },
            });
            node.set("location", location());
            node.set("style", &one["style"]);
            // The picture itself is no style: it is read above.
            let open = one["unresolvedStyle"].items().iter();
            let is_other = |one: &&Json| {
                let text = one["text"].str().unwrap_or_default();
                !text.starts_with("android:src=")
            };
            let open: Vec<&Json> = open.filter(is_other).collect();
            if !open.is_empty() {
                node.set("unresolvedStyle", open);
            }
            if one["control"].truthy() {
                node.extend(&control_of(one, &id, scheme, states));
            } else {
                node.set("children", Json::Arr(Vec::new()));
            }
            nodes.push(node);
        }
        // Every element stands after its parent, so the last ones are whole first.
        for at in (1..nodes.len()).rev() {
            let Some(parent) = elements[at]["parent"].num() else {
                return Err("a layout with several roots".into());
            };
            let node = nodes.pop().ok_or("a layout without elements")?;
            let parent = nodes
                .get_mut(parent as usize)
                .ok_or("an element before its parent")?;
            let Some(Json::Arr(children)) = parent.get_mut("children") else {
                return Err("an element without children".into());
            };
            // Its own texts stand first, and later elements were put there before this one.
            let own = elements_own(children);
            children.insert(own, node);
        }
        nodes
            .pop()
            .ok_or_else(|| "a layout without elements".into())
    }

    /// Bars that stay on the screen take room of their own; others only show while something
    /// scrolls.
    pub fn android_environment(&self, one: &Json) -> Result<Json> {
        let is_fixed = self.layout(one)?.contains(r#"fadeScrollbars="false""#);
        Ok(is_fixed.then(classic_bars).into())
    }

    /// The model of a case whose `tree` holds the widgets and what they were given.
    pub fn fact_tree(&self, platform: &str, one: &Json, scheme: Option<&str>) -> Result<Json> {
        let tree = &one["tree"];
        if !tree["type"].truthy() {
            return self.fact_node(tree, platform, "case", &Json::Absent);
        }
        let mut node = self.widget_tree(platform, tree)?;
        if let Some(scheme) = scheme {
            in_scheme(&mut node, scheme);
        }
        Ok(node)
    }

    /// The parts of an element that are no style of the toolkit: its text, its picture, where
    /// its parent puts it, the family of a font of its own, and the row a wheel starts at. The
    /// second list are the marks on its text.
    fn parts_of(&self, piece: &Json) -> Result<(Json, Json, Vec<Json>)> {
        let mut style = obj! {};
        if piece["family"].truthy() {
            style.set("fontFamily", keyword(&piece["family"]));
        }
        if piece["anchors"].truthy() {
            style.set("anchorName", keyword(ANCHOR));
        }
        let at = &piece["at"];
        if at.truthy() {
            style.set("position", keyword("absolute"));
            style.set("left", dp(&at["left"]));
            style.set("top", dp(&at["top"]));
        }
        let bar = &piece["scrollbar"];
        if bar.truthy() {
            style.set("scrollbarThickness", dp(&bar["thickness"]));
            let color = obj! {
                "kind" => "scrollbarColor", "thumb" => &bar["color"], "track" => "#00000000",
            };
            style.set("scrollbarColor", color);
        }
        let selection = &piece["selection"];
        if selection.truthy() {
            let mark = obj! {
                "property" => "background",
                "value" => super::content::color(&selection["color"]),
                "when" => obj! { "highlight" => "selection" },
                "from" => from("selection"),
            };
            return Ok((obj! {}, style, vec![mark]));
        }
        if let Some(name) = piece["picture"].told().and_then(Json::str) {
            return Ok((self.image(name)?, style, Vec::new()));
        }
        if !piece.has("value") {
            return Ok((obj! {}, style, Vec::new()));
        }
        let mut props = obj! {
            "type" => literal("text"), "value" => literal(&piece["value"]),
        };
        if piece["states"].items().iter().any(|one| one.is("focused")) {
            props.set("data-dui-control-focused", literal(""));
        }
        Ok((obj! { "props" => props }, style, Vec::new()))
    }

    /// `parent` is the direction of the row or column that the piece stands in, where a rule
    /// asks.
    fn fact_node(&self, piece: &Json, platform: &str, id: &str, parent: &Json) -> Result<Json> {
        let tag = piece["tag"].str().unwrap_or_default();
        let given: Vec<Json> = piece["facts"]
            .items()
            .iter()
            .map(|fact| {
                let mut given = obj! { "platform" => platform, "direction" => "ltr" };
                given.set("parent", parent.told().map(Json::from));
                given.extend(fact);
                given.with("from", from(&fact["path"]))
            })
            .collect();
        let args = Json::Arr(vec![given.into(), missing(), obj! { "unordered" => true }]);
        let converted = self.native.ask("convertElement", args)?;
        let (parts, placed, marks) = self.parts_of(piece)?;
        let orientation = &piece["orientation"];
        let mut base = widget(platform, "");
        base.extend(&widget(platform, tag));
        if orientation.is("vertical") {
            base.set("direction", keyword("column"));
        }
        base.extend(&placed);
        let mut inside = Vec::new();
        if piece.has("text") {
            inside.push(text_node(&piece["text"], format!("{id}/text")));
        }
        for (at, child) in piece["children"].items().iter().enumerate() {
            let mut node = self.fact_node(child, platform, &format!("{id}.{at}"), orientation)?;
            // The row that a wheel starts at stands in its middle.
            if piece.has("item") {
                node.push(
                    "style",
                    said("scrollSnapAlign", &keyword("center center"), tag),
                );
                if piece["item"].num() == Some(at as f64) {
                    node.push(
                        "style",
                        said("initialScrollTarget", &keyword("nearest"), tag),
                    );
                }
            }
            inside.push(node);
        }
        let base = base.entries().iter();
        let mut style: Vec<Json> = base
            .map(|(property, value)| said(property, value, tag))
            .collect();
        style.extend(converted["style"].items().iter().cloned());
        style.extend(marks);
        let mut node = obj! {
            "kind" => "element", "id" => id, "tag" => tag, "location" => location(),
        };
        node.extend(&parts);
        node.set("style", style);
        if !converted["unresolvedStyle"].items().is_empty() {
            node.set("unresolvedStyle", &converted["unresolvedStyle"]);
        }
        Ok(node.with("children", inside))
    }

    /// A control that an app gave a style, whose `type` and arguments the converter reads.
    fn widget_tree(&self, platform: &str, tree: &Json) -> Result<Json> {
        let whole = |fact: &Json| {
            let mut given = obj! { "platform" => platform, "direction" => "ltr" };
            given.extend(fact);
            given.with("from", from(&fact["path"]))
        };
        // A widget in an argument of another has its facts as well.
        fn read(value: &Json, whole: &dyn Fn(&Json) -> Json) -> Json {
            match value {
                Json::Arr(items) => {
                    let items = items.iter().map(|item| read(item, whole));
                    Json::Arr(items.collect())
                }
                Json::Obj(entries) => {
                    let mut found = obj! {};
                    for (name, one) in entries {
                        let one = if name == "facts" {
                            Json::Arr(one.items().iter().map(whole).collect())
                        } else {
                            read(one, whole)
                        };
                        found.set(name.as_str(), one);
                    }
                    found
                }
                Json::Absent | Json::Null | Json::Bool(_) | Json::Num(_) | Json::Str(_) => {
                    value.clone()
                }
            }
        }
        let facts: Vec<Json> = tree["facts"].items().iter().map(whole).collect();
        let root = obj! {
            "platform" => platform.to_lowercase(), "type" => &tree["type"],
            "arguments" => read(&tree["arguments"], &whole), "facts" => facts,
            "location" => location(), "id" => "case",
        };
        self.native.ask("convertedTree", [root])
    }
}

/// How many nodes of an element are its own texts, which have no elements in them.
fn elements_own(children: &[Json]) -> usize {
    let is_text = |node: &Json| node["kind"].is("text");
    children
        .iter()
        .position(|node| !is_text(node))
        .unwrap_or(children.len())
}

/// The control of an element in the scheme and the states of the case, with its texts.
fn control_of(one: &Json, id: &str, scheme: &str, states: &Json) -> Json {
    let texts = one["controlTexts"].entries().iter();
    let slots: Vec<(&str, Json)> = texts
        .map(|(slot, text)| (slot.as_str(), text_node(text, format!("{id}/{slot}"))))
        .collect();
    let mut state: Vec<&Json> = Vec::new();
    for name in one["control"]["state"].items().iter().chain(states.items()) {
        if !state.contains(&name) {
            state.push(name);
        }
    }
    let mut control = one["control"].clone().with("scheme", scheme);
    if !state.is_empty() {
        control.set("state", state);
    }
    if !slots.is_empty() {
        let mut named = obj! {};
        for (slot, node) in &slots {
            named.set(*slot, [&node["id"]]);
        }
        control.set("slots", named);
    }
    let children: Vec<Json> = slots.into_iter().map(|(_, node)| node).collect();
    obj! { "control" => control, "children" => children }
}

/// Android's Host.java records `system.scales` and names each picture with the scale of its
/// screen. Studio.java sets the hardware density from that same screen (MEDIUM or XHIGH). The
/// comparison scale only selects a capture.
pub fn android_picture_density(system: &Json, scale: f64) -> Option<f64> {
    let known = system["scales"].items().iter().filter_map(Json::num);
    known
        .filter(|density| [1.0, 2.0].contains(density))
        .find(|density| *density == scale)
}

fn classic_bars() -> Json {
    obj! {
        "language" => "en-US", "languageSource" => "state",
        "scrollbar" => obj! { "type" => "classic" },
    }
}

// Cases that a host records as elements with the facts of its toolkit.

fn dp(value: impl Into<Json>) -> Json {
    length(value, "dp")
}
/// A value that the widget itself says.
fn said(property: &str, value: &Json, tag: &str) -> Json {
    obj! { "property" => property, "value" => value, "from" => from(tag) }
}

/// The name of the widget that a popover belongs to.
const ANCHOR: &str = "--anchor";

/// A text field without decoration, whose text stands at its very edge.
fn bare_field() -> Json {
    obj! {
        "appearance" => keyword("none"),
        "borderWidth" => dp(0), "paddingTop" => dp(0), "paddingBottom" => dp(0),
        "paddingStart" => dp(0), "paddingEnd" => dp(0),
        "background" => super::content::color("#00000000"),
    }
}

/// What a widget of each toolkit is before its arguments say anything, by its name.
fn widget(platform: &str, tag: &str) -> Json {
    let word = |value: &str| keyword(value);
    let line = || length(1, "lh");
    match (platform, tag) {
        ("Flutter", "") => obj! {
            "boxSizing" => word("border-box"), "shrink" => number(0),
            "pixelSnapping" => word("none"),
        },
        // The cursor is as high as its line, unless `cursorHeight` says otherwise.
        ("Flutter" | "GTK", "input") => bare_field().with("caretHeight", line()),
        ("Flutter", "Paragraph") => obj! {
            "display" => word("block"), "whiteSpace" => word("pre-wrap"),
        },
        ("Flutter" | "Compose", "Span") | ("GTK", "TextTag") => obj! {
            "display" => word("inline"),
        },
        ("Flutter", "RawScrollbar") => obj! {
            "overflowX" => word("hidden"), "overflowY" => word("scroll"),
        },
        ("Flutter", "ListWheelScrollView") => obj! {
            "overflowY" => word("auto"), "scrollSnapType" => word("y mandatory"),
        },
        ("Flutter", "Stack") | ("GTK", "Room") => obj! { "position" => word("relative") },
        ("Compose", "") => obj! {
            "boxSizing" => word("border-box"), "shrink" => number(0),
            "pixelSnapping" => word("round"),
        },
        // A basic text field: no decoration, and the text at its very edge.
        ("Compose", "input") => bare_field(),
        // Text that is not to move stands on whole pixels, glyph by glyph (`TextMotion.Static`).
        ("Compose", "Text") => obj! {
            "display" => word("block"), "whiteSpace" => word("pre-wrap"),
            "glyphPlacement" => word("pixel"), "glyphAdvanceRounding" => word("device-pixel"),
        },
        ("Compose", "Paragraph") => obj! { "display" => word("block") },
        ("GTK", "") => obj! {
            "boxSizing" => word("border-box"), "shrink" => number(0),
            "pixelSnapping" => word("text-point"), "textWidthRounding" => word("whole"),
            "fontMetricsRounding" => word("none"),
        },
        ("GTK", "Box") => obj! { "display" => word("flex"), "direction" => word("row") },
        // A label that is wider than its text has it in the middle (`xalign`).
        ("GTK", "Label") => obj! { "textAlign" => word("center") },
        // A line is as high as the text in it, whatever the font of the view.
        ("GTK", "TextView") => obj! {
            "display" => word("block"), "whiteSpace" => word("pre-wrap"),
            "lineStrutFontSize" => dp(0), "lineStrutLineHeight" => number(0),
            "lineStrutLeading" => number(0),
        },
        // It asks for no room for what it scrolls, only for the size it was given.
        ("GTK", "ScrolledWindow") => obj! {
            "overflowX" => word("scroll"), "overflowY" => word("scroll"),
            "width" => dp(0), "height" => dp(0),
        },
        ("GTK", "Popover") => obj! {
            "position" => word("absolute"), "placementAnchor" => word(ANCHOR),
        },
        (_, _) => obj! {},
    }
}

/// The selected part of a case, from the places of its first and last letters in the whole text.
pub fn fact_selection(one: &Json) -> Result<Json> {
    fn walk<'a>(piece: &'a Json, id: &str, texts: &mut Vec<(String, &'a str)>) {
        if let Some(text) = piece["text"].str() {
            texts.push((format!("{id}/text"), text));
        }
        for (at, child) in piece["children"].items().iter().enumerate() {
            walk(child, &format!("{id}.{at}"), texts);
        }
    }
    let selection = &one["tree"]["selection"];
    if !selection.truthy() {
        return Ok(Json::Absent);
    }
    let mut texts = Vec::new();
    walk(&one["tree"], "case", &mut texts);
    let point = |name: &str, is_last: bool| -> Result<Json> {
        let mut rest = selection[name].number();
        for (node, text) in &texts {
            let units = text.encode_utf16().count() as f64;
            if rest < units || (is_last && rest == units) {
                return Ok(obj! { "node" => node.as_str(), "offset" => bytes_before(text, rest) });
            }
            rest -= units;
        }
        Err("the selection goes past the text".into())
    };
    Ok(obj! { "start" => point("start", false)?, "end" => point("end", true)? })
}

/// The bytes of a text before its UTF-16 unit of this number. Half of a pair counts as the three
/// bytes of the mark that stands for it.
fn bytes_before(text: &str, units: f64) -> usize {
    let mut left = units.max(0.0) as usize;
    let mut bytes = 0;
    for letter in text.chars() {
        if left < letter.len_utf16() {
            return bytes + 3 * left;
        }
        left -= letter.len_utf16();
        bytes += letter.len_utf8();
    }
    bytes
}

/// A case with a scroll bar draws it all the time.
pub fn fact_environment(one: &Json) -> Json {
    fn has_bar(piece: &Json) -> bool {
        piece["scrollbar"].truthy() || piece["children"].items().iter().any(has_bar)
    }
    has_bar(&one["tree"]).then(classic_bars).into()
}

/// Every control of the tree in the scheme the host drew it in.
fn in_scheme(node: &mut Json, scheme: &str) {
    if let Some(control) = node.get_mut("control")
        && control["scheme"].is_none()
    {
        control.set("scheme", scheme);
    }
    for child in node.items_mut("children") {
        in_scheme(child, scheme);
    }
}

/// The styles of a box that has this width and height.
pub fn sized_as(frame: &Json) -> Vec<Json> {
    ["width", "height"]
        .map(|side| declare(side, px(&frame[side])))
        .to_vec()
}
