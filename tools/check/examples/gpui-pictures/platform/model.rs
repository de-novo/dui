//! The model of a case of a platform host: the window's background with the control at the
//! margin, in the states, the texts and the size that the host gave it.
use super::{
    Result,
    content::{
        color, content_nodes, declare, element, given_style, keyword, location, px, size_name,
        text_node,
    },
    json::{Json, obj},
    run::{Run, document_style, host_file},
    styles::{android_picture_density, fact_environment, fact_selection, sized_as},
};
use crate::platform::hosts::Tree;

/// Where each recorded text of the host goes in the control, by kind.
fn slot_of<'a>(name: &'a str, kind: &str) -> Option<&'a str> {
    match (name, kind) {
        ("title", "group-box" | "keyboard-shortcuts-row" | "about-dialog") => Some("title"),
        ("title", _) => Some("label"),
        ("string", "text-label") => Some("content"),
        ("string" | "detail", _) => Some("text"),
        ("heading", _) => Some("title"),
        // Names that the hosts and the looks share: the words of a button for a permission, and
        // what the dialog about an app says.
        (
            "subtitle" | "placeholder" | "content" | "month" | "year" | "value" | "lock" | "unlock"
            | "version" | "website" | "legal" | "license" | "document",
            _,
        ) => Some(name),
        (_, _) => None,
    }
}

/// One item of a control: a segment whose label is `text`, in the scheme, look and state of its
/// parent. The parent's numbers name the item that is selected (`index`), pointed at (`hovered`)
/// or asks for attention (`attention`).
fn segment(text: &Json, at: usize, numbers: &Json, parent: &Json) -> Json {
    let id = format!("segment.{}", text.shown());
    let label = format!("{id}/label");
    let is_at = |name: &str| numbers[name].num() == Some(at as f64);
    let given = parent["state"].items().iter();
    let mut state: Vec<Json> = given.filter(|one| !one.is("selected")).cloned().collect();
    for (name, number) in [("selected", "index"), ("hovered", "hovered")] {
        if is_at(number) {
            state.push(name.into());
        }
    }
    let mut control = obj! {
        "kind" => "segment", "look" => &parent["look"], "scheme" => &parent["scheme"],
        "slots" => obj! { "label" => [label.as_str()] },
    };
    if !state.is_empty() {
        control.set("state", state);
    }
    if is_at("attention") {
        control.set("numbers", obj! { "attention" => 1 });
    }
    obj! {
        "kind" => "element", "id" => id, "tag" => "Control", "location" => location(),
        "control" => control, "children" => [text_node(text, label)],
    }
}

/// The letters that a field of the host has selected, as its case counts them.
fn selected_letters(one: &Json, element: &Json) -> Json {
    let numbers = &one["numbers"];
    if !numbers["selecting"].truthy() {
        return Json::Absent;
    }
    let node = &element["control"]["slots"]["text"][0];
    let at = |name: &str| obj! { "node" => node, "offset" => &numbers[name] };
    obj! { "start" => at("selection-start"), "end" => at("selection-end") }
}

impl Run<'_> {
    /// The control of a case, in the frame of the host's layout.
    fn control_node(&self, one: &Json, scene: &str) -> Json {
        let kind = one["kind"].str().unwrap_or_default();
        let scheme = self.scheme(scene);
        let mut state = one["states"].items().to_vec();
        if scene.ends_with("inactive") {
            state.push("inactive".into());
        }
        let look = self.look_of(one);
        let mut control = obj! { "kind" => &one["kind"], "look" => look, "scheme" => scheme };
        control.set("variant", one["variant"].told().map(Json::from));
        control.set("size", one["size"].told().and_then(Json::str).map(size_name));
        if !state.is_empty() {
            control.set("state", state);
        }
        control.set("numbers", one["numbers"].told().map(Json::from));
        let mut children: Vec<Json> = Vec::new();
        let mut slots = obj! {};
        for (name, value) in one["texts"].entries() {
            let texts = match value {
                Json::Arr(texts) => texts.as_slice(),
                text => std::slice::from_ref(text),
            };
            // Texts the host records as items are controls of their own in the content.
            if name == "segments" {
                let items = texts.iter().enumerate();
                children.extend(
                    items.map(|(at, text)| segment(text, at, &one["numbers"], &control)),
                );
                continue;
            }
            let Some(slot) = slot_of(name, kind) else {
                continue;
            };
            for text in texts {
                let child = format!("{slot}.{}", children.len());
                children.push(text_node(text, child.as_str()));
                if slot != "content" {
                    slots.push(slot, child);
                }
            }
        }
        if !slots.entries().is_empty() {
            control.set("slots", slots);
        }
        // The content of the case, and what a staged case was given by slot.
        let on_surface = &self.measured["colors"]["onSurface"];
        children.extend(content_nodes(one, "piece", &mut control, on_surface));
        let given = &one["given"];
        let staged = obj! { "slots" => &given["slots"] };
        children.extend(content_nodes(&staged, "given", &mut control, on_surface));
        // Content the host's own layout placed inside the control, such as the label of a table
        // row, stands where the host put it: the app's layout, not the look.
        let placed = &one["parts"]["contentFrame"];
        if placed.truthy() {
            let is_content =
                |child: &Json| child["id"].str().is_some_and(|id| id.starts_with("content."));
            let (content, others): (Vec<Json>, Vec<Json>) =
                children.into_iter().partition(is_content);
            let style = vec![declare("marginStart", px(&placed["x"]))];
            let holder = element("content.placed", "div", style).with("children", content);
            children = others;
            children.push(holder);
        }
        let mut element = obj! {
            "kind" => "element", "id" => "control", "tag" => "Control", "location" => location(),
            "control" => control,
        };
        // The control takes the frame the host's layout gave it, as a container would: AppKit
        // rounds a fitting size up to whole points, so a 64.5pt button is 65pt wide, and that
        // rounding is the window's layout, not the look.
        let mut style = None;
        if !self.host.frames_room(one) {
            style = Some(sized_as(&one["geometry"]["frame"]));
        } else if given.truthy() {
            // A size the app gave the control, as a container gives one, stays the app's layout.
            style = Some(given_style(given));
        }
        let mut more = Vec::new();
        // The color the application chose in the control, and the one it put behind it.
        for property in ["accentColor", "background", "color"] {
            if given[property].truthy() {
                more.push(declare(property, color(&given[property])));
            }
        }
        // The font of the system in a size of the app's own.
        if given["fontSize"].truthy() {
            more.push(declare("fontFamily", keyword("system-ui")));
            more.push(declare("fontSize", px(&given["fontSize"])));
        }
        if given["lineHeight"].truthy() {
            more.push(declare("lineHeight", px(&given["lineHeight"])));
        }
        // What the app's own arguments of the control say as style.
        for (property, value) in one["style"].entries() {
            more.push(declare(property, keyword(value)));
        }
        // The color a chooser holds is the app's own accent color of it.
        if one["texts"]["color"].truthy() {
            more.push(declare("accentColor", color(&one["texts"]["color"])));
        }
        if style.is_some() || !more.is_empty() {
            let mut style = style.unwrap_or_default();
            style.extend(more);
            element.set("style", style);
        }
        if !children.is_empty() {
            element.set("children", children);
        }
        element
    }

    /// The tree of a case that sets style values, for the cases that have one.
    fn tree_of(&self, one: &Json, scheme: &str) -> Result<Option<Json>> {
        let facts = self.host.toolkit.filter(|_| one["tree"].truthy());
        let tree = match self.host.tree.or(facts.map(Tree::Facts)) {
            Some(Tree::Facts(platform)) => self.styles.fact_tree(platform, one, scheme)?,
            Some(Tree::Layout) => {
                let density = android_picture_density(&self.measured["system"], self.scale as f64);
                self.styles.android_tree(one, scheme, density)?
            }
            None => return Ok(None),
        };
        Ok(Some(tree))
    }

    fn environment(&self, one: &Json) -> Result<Json> {
        match self.host.tree {
            Some(Tree::Layout) if self.host.has_environment => self.styles.android_environment(one),
            Some(_) if self.host.has_environment => Ok(fact_environment(one)),
            Some(_) | None => Ok(Json::Absent),
        }
    }

    /// A model of one case in one scene: the window background with the control at the margin.
    pub fn model(
        &self,
        id: &str,
        one: &Json,
        scene: &str,
        (width, height): (usize, usize),
    ) -> Result<Json> {
        let is_dark = scene.starts_with("dark");
        let background = self.window_of(one, is_dark);
        if let Some(values) = &self.values {
            let place = (self.host.margin, background);
            return values.model(id, one, is_dark, (width, height), place);
        }
        let node = match self.tree_of(one, self.scheme(scene))? {
            Some(node) => node,
            None => self.control_node(one, scene),
        };
        let selection = if self.host.has_selection {
            fact_selection(one)?
        } else {
            Json::Absent
        };
        let selection = selection.or(&selected_letters(one, &node)).clone();
        let zero = Json::from(0);
        let room = if self.host.frames_room(one) {
            let inset = || px(one["given"]["inset"].or(&zero));
            let mut style = sized_as(&one["geometry"]["frame"]);
            style.extend([
                declare("boxSizing", keyword("border-box")),
                declare("paddingStart", inset()),
                declare("paddingEnd", inset()),
                declare("direction", keyword("column")),
                declare("alignItems", keyword("start")),
            ]);
            element("room", "div", style).with("children", [node])
        } else {
            node
        };
        let margin = self.margin_of(one);
        let mut style = vec![
            declare("boxSizing", keyword("border-box")),
            declare("width", px(width)),
            declare("height", px(height)),
            declare("background", color(background)),
        ];
        // The content color of the window, where the host has one: what stands in it without a
        // color of its own takes it.
        let content = &self.measured["colors"]["onSurface"][self.scheme_name(is_dark)];
        if content.truthy() {
            style.push(declare("color", color(content)));
        }
        style.extend([
            declare("direction", keyword("column")),
            declare("alignItems", keyword("start")),
            declare("paddingEnd", px(margin)),
            declare("paddingBottom", px(margin)),
            declare("paddingStart", px(margin)),
            // `lower`: the part of a pixel by which the control starts below the picture's own
            // first row.
            declare("paddingTop", px(margin + one["lower"].num().unwrap_or(0.0))),
        ]);
        let root = element("root", "div", style).with("children", [room]);
        Ok(obj! {
            "schemaVersion" => 1,
            "environment" => self.environment(one)?,
            "textSelection" => selection,
            "extractor" => obj! { "name" => "compare-platform-pictures", "version" => "1" },
            "files" => [host_file()],
            "components" => [obj! {
                "id" => format!("host#{id}"), "name" => id,
                "location" => location(), "root" => root,
            }],
            "documentStyle" => document_style(13.0, is_dark),
        })
    }
}
