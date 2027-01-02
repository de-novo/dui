//! The models of the cases that show one native value each (`scripts/platforms/value-cases`). A
//! case holds only what an application sets on the toolkit's own objects, and the model holds
//! what the converter makes of the same facts: nothing here says how dui should draw a case.
use super::{
    Result,
    content::{declare, element, from, keyword, location, number, px, text_node},
    json::{Json, obj},
    native::{Native, call},
    styles::image_source,
};

/// The operating system of a host of values, its toolkit and its look.
#[derive(Clone, Copy)]
struct System {
    name: &'static str,
    toolkit: &'static str,
    look: &'static str,
}
const IOS: System = System {
    name: "iOS",
    toolkit: "UIKit",
    look: "uikit",
};
const MACOS: System = System {
    name: "macOS",
    toolkit: "AppKit",
    look: "appkit",
};

fn environment() -> Json {
    obj! { "contentSize" => "large" }
}

pub struct Values<'a> {
    native: &'a Native<'a>,
    host: &'static str,
    system: System,
    /// The cases of the host and the pictures that they show.
    cases: Json,
    pictures: Json,
}

/// A case with what the application sets, as `cases` holds it.
struct Case<'a> {
    values: &'a Values<'a>,
    system: System,
}

/// The places of the texts of a node, from the frames that its facts give. A view of SwiftUI
/// has no frame of its own: its text is somewhere in the box around it.
fn text_places(one: &Json, around: &Json, places: &mut Vec<Json>) {
    let is_frame = |fact: &&Json| fact[0].str().is_some_and(|path| path.ends_with(".frame"));
    let own = one["facts"].items().iter().find(is_frame);
    let frame = own.map(|fact| &fact[1]).filter(|frame| frame.truthy());
    let frame = frame.map_or_else(
        || around.clone(),
        |own| {
            let side = |name: &str| own[name]["value"].number();
            obj! {
                "x" => around["x"].number() + side("x"), "y" => around["y"].number() + side("y"),
                "width" => side("width"), "height" => side("height"),
            }
        },
    );
    if one.has("text") {
        places.push(obj! { "text" => &one["text"], "frame" => &frame });
    }
    for child in one["children"].items() {
        text_places(child, &frame, places);
    }
}

impl<'a> Values<'a> {
    pub fn new(native: &'a Native<'a>, host: &'static str) -> Result<Self> {
        let folder = "scripts/platforms/value-cases";
        let none = || Json::Arr(Vec::new());
        let mut found = native.batch(vec![
            call(&format!("{folder}/index.mts#cases"), none()),
            call(&format!("{folder}/pictures.mts#pictures"), none()),
        ])?;
        let pictures = found.pop().unwrap_or_default();
        let cases = found.pop().unwrap_or_default()[host].clone();
        let system = if host == "appkit" { MACOS } else { IOS };
        Ok(Values {
            native,
            host,
            system,
            cases,
            pictures,
        })
    }

    /// The measured document of a value host as the comparison reads one: each case with its
    /// frame.
    pub fn cases(&self, measured: &Json) -> Result<Json> {
        let mut found = obj! {};
        for (id, one) in measured["cases"].entries() {
            // Some hosts read the tree from the running toolkit, including its row frames.
            let sample = one["root"].truthy().then_some(one);
            let case = sample.unwrap_or(&self.cases[id.as_str()]);
            if case.is_none() {
                return Err(format!("{id}: no such case of the {} values", self.host).into());
            }
            let mut labels = Vec::new();
            let origin = obj! { "x" => 0, "y" => 0 };
            text_places(&case["root"], &origin, &mut labels);
            if case.has("shows") && !case["shows"].is_none() {
                for label in &mut labels {
                    label.set("text", &case["shows"]);
                }
            }
            let frame = obj! { "width" => &one["size"][0], "height" => &one["size"][1] };
            let none = || Json::Arr(Vec::new());
            let made = obj! {
                "sample" => sample.map(Json::from), "kind" => id.as_str(), "states" => none(),
                "source" => "case", "scenes" => obj! {},
                "exact" => &case["exact"], "limit" => &case["limit"], "gap" => &one["gap"],
                "geometry" => obj! { "frame" => frame },
                "parts" => obj! { "labels" => labels },
            };
            found.set(id.as_str(), made);
        }
        let window = obj! { "window" => &measured["window"] };
        Ok(measured.clone().with("colors", window).with("cases", found))
    }

    /// The model of one case: the window's color with the case at the margin.
    pub fn model(
        &self,
        id: &str,
        one: &Json,
        is_dark: bool,
        (width, height): (usize, usize),
        (margin, background): (f64, &Json),
    ) -> Result<Json> {
        let frame = &one["geometry"]["frame"];
        let own = one["sample"].or(&self.cases[id]);
        let case = Case {
            values: self,
            system: self.system,
        };
        let place = element(
            "case",
            "div",
            vec![
                declare("position", keyword("absolute")),
                declare("left", px(margin)),
                declare("top", px(margin)),
                declare("width", px(&frame["width"])),
                declare("height", px(&frame["height"])),
            ],
        )
        .with("children", [case.root(own)?]);
        // What the look of a platform says of every text: an iPhone leaves the ascent of a font
        // as it is and puts the baseline on the next device pixel.
        let mut style = Vec::new();
        if self.host == "iphone" {
            style.push(declare("fontMetricsRounding", keyword("none")));
            style.push(declare("glyphPlacement", keyword("row-under")));
        }
        style.extend([
            declare("position", keyword("relative")),
            declare("width", px(width)),
            declare("height", px(height)),
            declare("background", super::content::color(background)),
        ]);
        let window = element("root", "div", style).with("children", [place]);
        Ok(obj! {
            "schemaVersion" => 1,
            "extractor" => obj! { "name" => "value-models", "version" => "1" },
            "files" => [super::run::host_file()],
            "components" => [obj! {
                "id" => format!("host#{id}"), "name" => id,
                "location" => location(), "root" => window,
            }],
            "documentStyle" => super::run::document_style(17.0, is_dark),
        })
    }
}

impl Case<'_> {
    /// The other values of a fact beside its path, its value and its unit.
    fn fact(&self, fact: &Json) -> Json {
        obj! {
            "platform" => self.system.name, "path" => &fact[0], "value" => &fact[1],
        }
    }

    /// The y axis of AppKit runs up unless a view says otherwise; those of the host do.
    fn axis(&self) -> Option<&'static str> {
        (self.system.look == "appkit").then_some("down")
    }

    /// The element of a case, which has to be converted whole.
    fn root(&self, case: &Json) -> Result<Json> {
        if !case["tree"].truthy() {
            let read = self.named(&case["root"], &Json::Absent);
            let tree = self
                .values
                .native
                .ask("@geometry.withOwnConstraints", [read])?;
            return self.node(&tree, "case.0");
        }
        let element = self.reader_tree(&case["root"])?;
        let all = std::iter::once(&element).chain(element["children"].items());
        let open = all.flat_map(|one| one["unresolvedStyle"].items());
        let reasons: Vec<String> = open.map(|one| one["reason"].shown()).collect();
        if !reasons.is_empty() {
            return Err(reasons.join("; ").into());
        }
        Ok(element)
    }

    /// A case as the reader of a whole tree hands it on: a view whose parent got its size later
    /// knows the earlier one, and constraints stand on the views that they move.
    fn named(&self, one: &Json, container: &Json) -> Json {
        let mut found = one.clone();
        let designed = found.take("designed");
        let (children, popover) = (found.take("children"), found.take("popover"));
        let facts: Vec<Json> = one["facts"]
            .items()
            .iter()
            .map(|fact| {
                let mut given = self.fact(fact);
                given.set("unit", &fact[2]);
                given.set("container", container);
                given.extend(&fact[3]);
                given
            })
            .collect();
        found.set("facts", facts);
        let size = |at: usize| obj! { "value" => &designed[at], "unit" => "dp" };
        let room = if designed.truthy() {
            obj! { "width" => size(0), "height" => size(1) }
        } else {
            Json::Absent
        };
        let all = |items: &Json, room: &Json| -> Json {
            let items = items.items().iter().map(|item| self.named(item, room));
            Json::Arr(items.collect())
        };
        if !children.is_none() {
            found.set("children", all(&children, &room));
        }
        if popover.truthy() {
            found.set("popover", all(&popover, &Json::Absent));
        }
        found
    }

    /// A case that goes through the reader of whole trees as the views of an application do.
    fn reader_tree(&self, root: &Json) -> Result<Json> {
        let mut tree = self.reader_node(root);
        tree.set("id", "case.0");
        tree.set("platform", self.system.name.to_lowercase());
        tree.set("location", location());
        self.values.native.ask("convertedTree", [tree])
    }

    fn reader_node(&self, one: &Json) -> Json {
        let view = one["view"].shown();
        let facts: Vec<Json> = one["facts"]
            .items()
            .iter()
            .map(|fact| {
                let mut given = self.fact(fact);
                given.set("unit", fact[2].told().map(Json::from));
                given.set("owner", view.as_str());
                given.set("direction", "ltr");
                given.set("environment", environment());
                given.set("yAxis", self.axis());
                given.set("from", from("host"));
                given.extend(&fact[3]);
                given
            })
            .collect();
        let mut node = obj! {
            "type" => format!("{}.{view}", self.system.toolkit), "id" => &one["id"],
        };
        node.set("arguments", one["values"].told().map(Json::from));
        node.set("facts", facts);
        if one["children"].truthy() {
            let children = one["children"].items().iter();
            let children = children.map(|child| self.reader_node(child));
            node.set("children", children.collect::<Vec<_>>());
        }
        node
    }

    /// The style that the converter makes of the facts of one node, and what else it says. A
    /// fact it cannot convert is an error: such a case would compare a picture without the value
    /// it is there for.
    fn style_of(&self, one: &Json, id: &str) -> Result<(Vec<Json>, Json)> {
        let facts: Vec<Json> = one["facts"]
            .items()
            .iter()
            .map(|fact| {
                let mut given = fact.clone();
                let unit = given.take("unit");
                let mut around = environment();
                around.extend(&fact["environment"]);
                given.set("unit", unit.told().map(Json::from));
                given.set("owner", &one["view"]);
                given.set("direction", "ltr");
                given.set("environment", around);
                if let Some(axis) = self.axis() {
                    given.set("yAxis", axis);
                }
                given.with("from", from("host"))
            })
            .collect();
        let args = Json::Arr(vec![facts.into()]);
        let mut found = self.values.native.ask("convertElement", args)?;
        let open = found.take("unresolvedStyle");
        let reasons: Vec<String> = open
            .items()
            .iter()
            .map(|one| one["reason"].shown())
            .collect();
        if !reasons.is_empty() {
            return Err(format!("{id}: {}", reasons.join("; ")).into());
        }
        let style = found.take("style").items().to_vec();
        Ok((style, found))
    }

    fn node(&self, one: &Json, id: &str) -> Result<Json> {
        let (mut style, rest) = self.style_of(one, id)?;
        let has_text = one.has("text");
        let view = one["view"].str().unwrap_or_default();
        if one["control"].truthy() {
            return Ok(self.control_of(one, id, style, &rest));
        }
        let mut children = Vec::new();
        for (at, child) in one["children"].items().iter().enumerate() {
            let own = child["id"].str().map(str::to_owned);
            children.push(self.node(child, &own.unwrap_or_else(|| format!("{id}.{at}")))?);
        }
        if one["popover"].truthy() {
            self.open_popover(&mut children, &one["popover"][0], &format!("{id}.popover"))?;
        }
        let mut first = Vec::new();
        // The text systems of Apple keep every space and end a line where the text does, unless
        // a line break mode says that it does not wrap.
        if has_text {
            first.push(declare("whiteSpace", keyword("pre-wrap")));
            children.insert(0, text_node(&one["text"], format!("{id}.text")));
        }
        // A text of SwiftUI takes as little room as it is given, no more than its lines need,
        // and fills its last line. A view that draws its own text draws nothing outside its
        // bounds.
        let outer = if view == "Text" {
            vec![
                declare("minWidth", px(0)),
                declare("textWidthBasis", keyword("longest-line")),
                declare("textWidthRounding", keyword("device-pixel")),
                declare("truncationPosition", keyword("end-filled")),
            ]
        } else if has_text {
            ["overflowX", "overflowY"]
                .map(|name| declare(name, keyword("clip")))
                .to_vec()
        } else {
            Vec::new()
        };
        first.splice(0..0, outer);
        // A label asks for whole device pixels and centers its lines from top to bottom.
        if view == "UILabel" {
            let label = [
                declare("textWidthRounding", keyword("device-pixel")),
                declare("alignContent", keyword("center")),
            ];
            first.splice(0..0, label);
        }
        style.splice(0..0, first);
        if one["symbol"].truthy() {
            return Ok(symbol_of(&one["symbol"], id, style, &rest));
        }
        // The view of a hosting controller centers what it holds.
        if view == "SwiftUI" {
            style.push(declare("alignItems", keyword("center")));
            style.push(declare("justifyContent", keyword("center")));
            style.push(declare("display", keyword("flex")));
        }
        if let Some(name) = one["picture"].str() {
            return self.picture_of(name, id, view == "UIImageView", style, &rest);
        }
        let mut node = element(id, "div", style);
        node.extend(&rest);
        if !children.is_empty() {
            node.set("children", children);
        }
        Ok(node)
    }

    /// An image view, which asks for the size of its picture, or the picture of a layer, which
    /// is the layer's own content: its values hold for the picture.
    fn picture_of(
        &self,
        name: &str,
        id: &str,
        is_view: bool,
        style: Vec<Json>,
        rest: &Json,
    ) -> Result<Json> {
        let bytes = self.values.pictures[name]["data"].items().iter();
        let bytes: Vec<u8> = bytes.filter_map(Json::num).map(|byte| byte as u8).collect();
        let mut props = obj! { "src" => image_source(&bytes) };
        if is_view {
            // The header of the file holds its size.
            for (property, at) in [("intrinsicWidth", 16), ("intrinsicHeight", 20)] {
                let side = bytes.get(at..at + 4).ok_or("a picture without a size")?;
                let side = side
                    .iter()
                    .fold(0.0, |sum, byte| sum * 256.0 + f64::from(*byte));
                props.set(property, super::content::literal(side));
            }
        }
        let shown = std::iter::once(declare("display", keyword("block")));
        let mut node = element(id, "img", shown.chain(style).collect()).with("props", props);
        node.extend(rest);
        Ok(node)
    }

    /// A control in the look of the platform, with a label.
    fn control_of(&self, one: &Json, id: &str, style: Vec<Json>, rest: &Json) -> Json {
        let label = format!("{id}.label");
        let control = one["control"].clone().with("look", self.system.look);
        let slots = obj! { "label" => [label.as_str()] };
        let mut node = element(id, "Control", style);
        node.extend(rest);
        node.set("control", control.with("slots", slots));
        node.with("children", [text_node(&one["text"], label)])
    }

    /// A view and the popover that it opens: the view that opens a popover is its anchor.
    fn open_popover(&self, children: &mut Vec<Json>, popover: &Json, id: &str) -> Result<()> {
        let mut content = self.node(popover, id)?;
        let source = children.first_mut().ok_or("a popover without a view")?;
        source.push("style", declare("anchorName", keyword("--source")));
        content.push("style", declare("position", keyword("absolute")));
        content.push("style", declare("placementAnchor", keyword("--source")));
        children.insert(1, content);
        Ok(())
    }
}

/// A picture of SF Symbols, which only the operating system has.
fn symbol_of(symbol: &Json, id: &str, mut style: Vec<Json>, rest: &Json) -> Json {
    if symbol.has("value") {
        style.push(declare("symbolVariableValue", number(&symbol["value"])));
    }
    let mut node = obj! {
        "kind" => "element", "tag" => "Image", "location" => location(), "id" => id,
    };
    node.extend(rest);
    node.set("style", style);
    node.with(
        "symbol",
        obj! { "set" => "sf-symbols", "name" => &symbol["name"] },
    )
}
