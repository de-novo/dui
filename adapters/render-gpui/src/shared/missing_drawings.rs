//! The inline drawings that a picture shows without a part or not at all, in words for a notice.

use super::{context::SharedPaintContext, painter::hidden};
use dui_layout::BoxNode;
use std::collections::BTreeMap;

/// Why something is missing in each drawing, and whether it is all of it, by node id.
pub(super) type MissingDrawings = BTreeMap<String, (String, bool)>;

impl SharedPaintContext {
    /// A line for each reason why a drawing that the page shows is missing or has a part missing,
    /// also in its frames.
    pub(crate) fn missing_drawings(&self, root: &BoxNode) -> Vec<String> {
        if self.missing_drawings.is_empty() && self.embedded.is_empty() {
            return Vec::new();
        }
        let mut counts = BTreeMap::new();
        self.count_missing(&self.scrolled_root(root), &mut counts);
        let line = |((reason, all), count): (&(String, bool), usize)| {
            let what = match (count, all) {
                (1, true) => "<svg>: it is missing".to_owned(),
                (1, false) => "<svg>: a part of it is missing".to_owned(),
                (_, true) => format!("{count} <svg>: they are missing"),
                (_, false) => format!("{count} <svg>: a part of each is missing"),
            };
            format!("{what} ({reason})")
        };
        counts.into_iter().map(line).collect()
    }

    fn count_missing<'a>(
        &'a self,
        node: &BoxNode,
        counts: &mut BTreeMap<&'a (String, bool), usize>,
    ) {
        if self.opacities.get(&node.id) == Some(&0.0) {
            return;
        }
        if let Some(missing) = self.missing_drawings.get(&node.id)
            && node.width > 0.0
            && node.height > 0.0
            // A partial notice already established visibility inside the drawing.
            // A failure of the whole drawing has no such descendant evidence.
            && (!missing.1 || !self.styles.get(&node.id).is_some_and(|values| hidden(values)))
        {
            *counts.entry(missing).or_default() += 1;
        }
        if let Some(frame) = self.embedded.get(&node.id) {
            let root = frame.context.scrolled_root(&frame.layout.tree.root);
            frame.context.count_missing(&root, counts);
        }
        for child in &node.children {
            self.count_missing(child, counts);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{RenderEnv, card::Card};
    use gpui::{PlatformTextSystem, TextSystem, WindowTextSystem};
    use serde_json::{Value, json};
    use std::{borrow::Cow, rc::Rc, sync::Arc};

    fn node(id: &str, tag: &str, props: Value, style: Value, children: Value) -> Value {
        let literal = |(name, value): (&String, &Value)| {
            (name.clone(), json!({"kind": "literal", "value": value}))
        };
        let props = props.as_object().expect("props").iter().map(literal);
        let props = props.collect::<serde_json::Map<_, _>>();
        let keyword = |(name, value): (&String, &Value)| {
            json!({"property": name, "value": {"kind": "keyword", "value": value},
                "from": {"syntax": "inline", "text": "", "location": place()}})
        };
        let style = style.as_object().expect("style").iter().map(keyword);
        json!({"kind": "element", "id": id, "tag": tag, "location": place(), "props": props,
            "style": style.collect::<Vec<_>>(), "children": children})
    }

    fn place() -> Value {
        json!({"file": "a.html", "line": 1, "column": 1, "start": 0, "end": 1})
    }

    #[test]
    fn a_path_can_decline_the_marker_offered_by_its_group_or_use() {
        let size = json!({"width":32,"height":16});
        let dot = node(
            "dot",
            "rect",
            json!({"width":3,"height":3}),
            json!({}),
            json!([]),
        );
        let marker = node(
            "m",
            "marker",
            json!({"id":"tip","xlink:title":"refused"}),
            json!({}),
            json!([dot]),
        );
        let source = node("source", "svg", size.clone(), json!({}), json!([marker]));
        let draw = |instance: bool, name: &str, style: Value| {
            let path = node(
                "p",
                "path",
                json!({"id":"line","d":"M1 1 L6 4 L12 8","stroke":"red"}),
                style,
                json!([]),
            );
            let mut props = json!({});
            props[name] = json!("url(#tip)");
            let children = if instance {
                props["href"] = json!("#line");
                let defs = node("d", "defs", json!({}), json!({}), json!([path]));
                let link = node("u", "use", props, json!({}), json!([]));
                json!([defs, link])
            } else {
                json!([node("g", "g", props, json!({}), json!([path]))])
            };
            let dest = node("dest", "svg", size.clone(), json!({}), children);
            undrawn(json!([source, dest]), true)
        };
        let mut failures = Vec::new();
        for instance in [false, true] {
            let shown = draw(instance, "marker-end", json!({}));
            assert_eq!(shown.len(), 1, "{shown:?}");
            assert!(shown[0].contains("another drawing") && shown[0].contains("xlink:title"));
            for (key, canonical, alias) in [
                ("pathMarkerStart", "marker-start", "markerStart"),
                ("pathMarkerMid", "marker-mid", "markerMid"),
                ("pathMarkerEnd", "marker-end", "markerEnd"),
            ] {
                for name in [canonical, alias] {
                    assert_eq!(draw(instance, name, json!({})), shown, "{instance} {name}");
                    let declined = draw(instance, name, json!({(key):"none"}));
                    if !declined.is_empty() {
                        failures.push((instance, name, declined));
                    }
                }
            }
        }
        assert!(failures.is_empty(), "{failures:?}");
    }

    fn undrawn(drawings: Value, executed: bool) -> Vec<String> {
        undrawn_with_tokens(drawings, executed, json!([]))
    }

    fn undrawn_with_tokens(drawings: Value, executed: bool, tokens: Value) -> Vec<String> {
        let root = node("root", "div", json!({}), json!({}), drawings);
        let model = json!({"schemaVersion": 1, "files": [], "tokens": tokens,
            "extractor": {"name": "test", "version": "1"},
            "components": [{"id": "page", "name": "page", "location": place(), "root": root}]});
        let env = RenderEnv {
            executed,
            ..RenderEnv::default()
        };
        crate::installed_fonts::WEB_TEST.set(true);
        let platform =
            gpui_renderer_wgpu::CosmicTextSystem::new_without_system_fonts("IBM Plex Sans");
        let faces = crate::web_faces().map(Cow::Borrowed);
        platform.add_fonts(faces.into()).expect("faces");
        let system = WindowTextSystem::new(Arc::new(TextSystem::new(Arc::new(platform))));
        let card = Card::lay_out(&model, &env, None, Rc::new(system)).expect("a card");
        card.undrawn()
    }

    #[test]
    fn failed_resources_use_the_same_attribute_spellings_as_serialization() {
        let draw = |tag: &str, name: &str| {
            let size = json!({"width":32,"height":16});
            let rect = node(
                "r",
                "rect",
                json!({"width":3,"height":3}),
                json!({}),
                json!([]),
            );
            let resource = node(
                "resource",
                tag,
                json!({"id":"part","xlink:title":"refused"}),
                json!({}),
                json!([rect]),
            );
            let source = node("source", "svg", size.clone(), json!({}), json!([resource]));
            let mut props = json!({"d":"M1 1 L6 4 L12 8","stroke":"red"});
            props[name] = json!("url(#part)");
            let path = node("path", "path", props, json!({}), json!([]));
            let dest = node("dest", "svg", size, json!({}), json!([path]));
            undrawn(json!([source, dest]), true)
        };
        let mut failures = Vec::new();
        for (tag, canonical, alias) in [
            ("mask", "mask", "mask"),
            ("marker", "marker-start", "markerStart"),
            ("marker", "marker-mid", "markerMid"),
            ("marker", "marker-end", "markerEnd"),
            ("clipPath", "clip-path", "clipPath"),
        ] {
            assert_eq!(
                crate::svg_files::svg_attr_name(alias).as_deref(),
                Some(canonical)
            );
            let shown = draw(tag, canonical);
            assert_eq!(shown.len(), 1, "{shown:?}");
            assert!(shown[0].contains("another drawing") && shown[0].contains("xlink:title"));
            if alias != canonical && draw(tag, alias) != shown {
                failures.push(alias);
            }
        }
        assert!(failures.is_empty(), "{failures:?}");
    }

    #[test]
    fn restored_leaf_inherits_a_failed_external_fill() {
        let page = |parent: Value, child: Value| {
            let size = json!({"width":32,"height":16});
            let stop = node(
                "stop",
                "stop",
                json!({"offset":0,"stop-color":"red"}),
                json!({}),
                json!([]),
            );
            let ink = node(
                "ink",
                "linearGradient",
                json!({"id":"red","xlink:title":"ink"}),
                json!({}),
                json!([stop]),
            );
            let source = node("source", "svg", size.clone(), json!({}), json!([ink]));
            let rect = node("r", "rect", json!({"width":8,"height":8}), child, json!([]));
            let group = node("g", "g", json!({"fill":"url(#red)"}), parent, json!([rect]));
            let off = node(
                "off",
                "use",
                json!({"href":"#red","opacity":0}),
                json!({}),
                json!([]),
            );
            let svg = node("s", "svg", size, json!({}), json!([off, group]));
            undrawn(json!([source, svg]), true)
        };
        let shown = page(json!({}), json!({}));
        assert_eq!(shown.len(), 1, "{shown:?}");
        assert!(shown[0].contains("another drawing") && shown[0].contains("xlink:title"));
        let hidden = json!({"visibility":"hidden"});
        assert!(page(hidden.clone(), json!({})).is_empty());
        assert_eq!(page(hidden, json!({"visibility":"visible"})), shown);
    }

    #[test]
    fn a_visible_leaf_keeps_the_failed_external_group_notice() {
        let page = |group_style: Value, leaf_style: Value, opacity: f64| {
            let size = json!({"width":32,"height":16});
            // The refused leaf has no DOM id. The failed copy is keyed by its group.
            let leaf = node(
                "r",
                "rect",
                json!({"width":8,"height":8,"xlink:title":"tile"}),
                leaf_style,
                json!([]),
            );
            let group = node("g", "g", json!({"id":"tile"}), group_style, json!([leaf]));
            let source = node(
                "source",
                "svg",
                size.clone(),
                json!({"display":"none"}),
                json!([group]),
            );
            let instance = node(
                "u",
                "use",
                json!({"href":"#tile","opacity":opacity}),
                json!({}),
                json!([]),
            );
            let svg = node("s", "svg", size, json!({}), json!([instance]));
            undrawn(json!([source, svg]), true)
        };
        let hidden = json!({"visibility":"hidden"});
        let visible = json!({"visibility":"visible"});
        let shown = page(json!({}), json!({}), 1.0);
        assert_eq!(shown.len(), 1, "{shown:?}");
        assert!(shown[0].contains("another drawing") && shown[0].contains("xlink:title"));
        let restored = page(hidden.clone(), visible.clone(), 1.0);
        let inherited = page(hidden.clone(), json!({}), 1.0);
        let transparent = page(hidden, visible, 0.0);
        assert_eq!((restored, inherited, transparent), (shown, vec![], vec![]));
    }

    #[test]
    fn visible_instances_keep_the_failed_copy_notice() {
        let page = |target_style: Value, consumers: Value| {
            let size = json!({"width":32,"height":16});
            let tile = node(
                "r",
                "rect",
                json!({"id":"tile","width":8,"height":8,"xlink:title":"tile"}),
                target_style,
                json!([]),
            );
            let source = node(
                "source",
                "svg",
                size.clone(),
                json!({"display":"none"}),
                json!([tile]),
            );
            let svg = node("s", "svg", size, json!({}), consumers);
            undrawn(json!([source, svg]), true)
        };
        let instance =
            |id, href: &str, style| node(id, "use", json!({"href":href}), style, json!([]));
        let tile = instance("u", "#tile", json!({}));
        let shown = page(json!({}), json!([tile]));
        assert_eq!(shown.len(), 1, "{shown:?}");
        assert!(shown[0].contains("another drawing") && shown[0].contains("xlink:title"));

        // A visible use of a local group instantiates the use in its definition.
        let group = node("g", "g", json!({"id":"local"}), json!({}), json!([tile]));
        let defs = node("d", "defs", json!({}), json!({}), json!([group]));
        let outer = instance("outer", "#local", json!({}));
        let off = instance("off", "#tile", json!({"visibility":"hidden"}));
        assert!(page(json!({}), json!([defs])).is_empty());
        assert!(page(json!({"visibility":"hidden"}), json!([tile])).is_empty());
        let hidden = instance("hide", "#local", json!({"visibility":"hidden"}));
        assert!(page(json!({}), json!([defs, hidden])).is_empty());
        let transparent = node("t", "g", json!({"opacity":0}), json!({}), json!([outer]));
        assert!(page(json!({"visibility":"visible"}), json!([defs, transparent])).is_empty());
        let cycle = node(
            "cycle",
            "g",
            json!({"id":"loop"}),
            json!({}),
            json!([instance("again", "#loop", json!({})), outer]),
        );
        let start = instance("start", "#loop", json!({}));
        let loop_defs = node(
            "loopdefs",
            "defs",
            json!({}),
            json!({}),
            json!([group, cycle]),
        );
        let cases = [
            ("cyclic sibling", page(json!({}), json!([loop_defs, start]))),
            ("local", page(json!({}), json!([defs, outer]))),
            ("hidden first", page(json!({}), json!([off, defs, outer]))),
            ("hidden last", page(json!({}), json!([defs, outer, off]))),
            (
                "target restores",
                page(json!({"visibility":"visible"}), json!([off])),
            ),
        ];
        let failures: Vec<_> = cases.into_iter().filter(|(_, got)| got != &shown).collect();
        assert!(failures.is_empty(), "{failures:?}");
    }

    #[test]
    fn table_tokens_reach_executed_card_notices() {
        let object = |id: &str, property: &str, token: &str| {
            let child = node(&format!("{id}w"), "div", json!({}), json!({}), json!([]));
            let mut part = node(
                &format!("{id}o"),
                "foreignObject",
                json!({}),
                json!({}),
                json!([child]),
            );
            part["style"] = json!([{
                "property":property,"value":{"kind":"token","token":token},
                "from":{"syntax":"inline","text":"","location":place()}
            }]);
            node(
                id,
                "svg",
                json!({"width":32,"height":16}),
                json!({}),
                json!([part]),
            )
        };
        let tokens = json!([
            {"id":"clear","name":"clear","group":"other","syntax":"inline","location":place(),"value":{"kind":"number","value":0}},
            {"id":"hide","name":"hide","group":"other","syntax":"inline","location":place(),"value":{"kind":"keyword","value":"hidden"}},
            {"id":"show","name":"show","group":"other","syntax":"inline","location":place(),"value":{"kind":"keyword","value":"visible"}}
        ]);
        let hidden = json!([
            object("a", "opacity", "clear"),
            object("b", "visibility", "hide")
        ]);
        assert!(undrawn_with_tokens(hidden, true, tokens.clone()).is_empty());
        let visible = json!([object("c", "visibility", "show")]);
        let said = undrawn_with_tokens(visible, true, tokens);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(
            said[0].starts_with("<svg>: a part of it is missing (foreignObject"),
            "{said:?}"
        );
    }

    #[test]
    fn a_drawing_that_is_seen_without_a_part_is_named() {
        let size = json!({"width": 32, "height": 16});
        let shown = |id: &str, style: Value| {
            let words = node(&format!("{id}w"), "div", json!({}), json!({}), json!([]));
            let object = json!([node(
                &format!("{id}o"),
                "foreignObject",
                json!({}),
                json!({}),
                json!([words])
            )]);
            node(id, "svg", size.clone(), style, object)
        };
        let refused = node(
            "r",
            "svg",
            json!({"width": 32, "height": 16, "xlink:title": "t"}),
            json!({}),
            json!([]),
        );
        let whole = node(
            "w",
            "svg",
            json!({"width": 32, "height": 16, "xmlns:data": "n"}),
            json!({}),
            json!([]),
        );
        let drawings = json!([
            shown("a", json!({})),
            shown("b", json!({})),
            shown("gone", json!({"display": "none"})),
            shown("hidden", json!({"visibility": "hidden"})),
            refused,
            whole,
        ]);
        let said = undrawn(drawings.clone(), true);
        assert_eq!(said.len(), 2, "{said:?}");
        assert!(
            said[0].starts_with("2 <svg>: a part of each is missing (foreignObject"),
            "{said:?}"
        );
        assert!(
            said[1].starts_with("<svg>: it is missing (") && said[1].contains("xlink:title"),
            "{said:?}"
        );
        // The picture of the sources is a preview, and says so.
        assert_eq!(undrawn(drawings, false), Vec::<String>::new());
    }

    fn drawing_with_object(
        root_style: Value,
        child_style: Value,
        text_style: Value,
    ) -> Vec<String> {
        let text = json!({"kind":"text","id":"t","location":place(),
                "parts":[{"kind":"literal","value":"x"}]});
        let div = node("d", "div", json!({}), text_style, json!([text]));
        let size = json!({"width":32,"height":16});
        let object = node(
            "o",
            "foreignObject",
            size.clone(),
            child_style,
            json!([div]),
        );
        let rect = node(
            "r",
            "rect",
            json!({"width":8,"height":8}),
            json!({}),
            json!([]),
        );
        let svg = node("s", "svg", size, root_style, json!([rect, object]));
        undrawn(json!([svg]), true)
    }

    #[test]
    fn a_visible_foreign_object_can_override_hidden_svg_visibility() {
        let draw = |outer, inner| drawing_with_object(outer, inner, json!({}));
        let hidden = json!({"visibility":"hidden"});
        let visible = json!({"visibility":"visible"});
        let none = json!({"display":"none"});
        let shown = draw(json!({}), visible.clone());
        assert_eq!(shown.len(), 1, "{shown:?}");
        assert!(shown[0].contains("foreignObject"));
        assert!(draw(hidden.clone(), json!({})).is_empty());
        assert!(draw(none, visible.clone()).is_empty());
        assert_eq!(draw(hidden, visible), shown);
    }

    #[test]
    fn an_unpainted_foreign_object_with_only_hidden_text_needs_no_notice() {
        let none = json!({"display":"none"});
        assert!(drawing_with_object(json!({}), json!({}), none).is_empty());
    }

    #[test]
    fn inherited_visibility_requires_a_visible_part_and_keeps_whole_failures_hidden() {
        let wrapper = |child: Value| {
            node(
                "outer",
                "div",
                json!({}),
                json!({"visibility":"hidden"}),
                json!([child]),
            )
        };
        let svg = |style: Value| {
            let content = node("d", "div", json!({}), style, json!([]));
            let object = node("o", "foreignObject", json!({}), json!({}), json!([content]));
            node(
                "s",
                "svg",
                json!({"width":32,"height":16}),
                json!({}),
                json!([object]),
            )
        };
        let hidden = svg(json!({}));
        assert!(undrawn(json!([wrapper(hidden)]), true).is_empty());
        let visible = svg(json!({"visibility":"visible"}));
        let notice = crate::inline_svg::missing_with_tokens(
            &visible,
            &RenderEnv {
                executed: true,
                ..RenderEnv::default()
            },
            &Default::default(),
            true,
        );
        assert!(matches!(notice,Some((reason,false)) if reason.contains("foreignObject")));
        let said = undrawn(json!([wrapper(visible)]), true);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].contains("foreignObject"));
        let refused = node(
            "r",
            "svg",
            json!({"width":32,"height":16,"xlink:title":"t"}),
            json!({}),
            json!([]),
        );
        assert!(undrawn(json!([wrapper(refused)]), true).is_empty());
    }

    #[test]
    fn a_failed_external_copy_follows_the_visibility_of_its_use() {
        let page = |wrapper: Value, children: Value| {
            let size = json!({"width":32,"height":16});
            // The serializer refuses xlink:title on the referenced rectangle.
            let rect = node(
                "r",
                "rect",
                json!({"id":"tile","width":8,"height":8,"xlink:title":"tile"}),
                json!({}),
                json!([]),
            );
            let source = node(
                "source",
                "svg",
                size.clone(),
                json!({"display":"none"}),
                json!([rect]),
            );
            let svg = node("s", "svg", size, json!({}), children);
            let host = node("w", "div", json!({}), wrapper, json!([svg]));
            undrawn(json!([source, host]), true)
        };
        let instance = |id: &str, style: Value, opacity: f64| {
            node(
                id,
                "use",
                json!({"href":"#tile","opacity":opacity}),
                style,
                json!([]),
            )
        };
        let draw = |wrapper, style, opacity| page(wrapper, json!([instance("u", style, opacity)]));
        let hidden = json!({"visibility":"hidden"});
        let visible = json!({"visibility":"visible"});
        let shown = draw(json!({}), json!({}), 1.0);
        assert_eq!(shown.len(), 1, "{shown:?}");
        assert!(shown[0].contains("another drawing") && shown[0].contains("xlink:title"));
        let on = instance("on", visible.clone(), 1.0);
        let off = instance("off", hidden.clone(), 1.0);
        for pair in [json!([on, off]), json!([off, on])] {
            assert_eq!(page(hidden.clone(), pair), shown);
        }
        for attrs in [json!({"opacity":0}), json!({"display":"none"})] {
            let group = node("group", "g", attrs, json!({}), json!([on]));
            assert!(page(json!({}), json!([group])).is_empty());
        }
        let cases = [
            ("inherited", draw(hidden.clone(), json!({}), 1.0), vec![]),
            ("restored", draw(hidden, visible, 1.0), shown),
            (
                "hidden use",
                draw(json!({}), json!({"visibility":"hidden"}), 1.0),
                vec![],
            ),
            ("transparent use", draw(json!({}), json!({}), 0.0), vec![]),
        ];
        let failures: Vec<_> = cases
            .into_iter()
            .filter(|(_, got, want)| got != want)
            .collect();
        assert!(failures.is_empty(), "{failures:?}");
    }

    #[test]
    fn a_declared_external_fill_needs_a_consumer_without_an_override() {
        let size = json!({"width":32,"height":16});
        let stop = node(
            "stop",
            "stop",
            json!({"offset":0,"stop-color":"red"}),
            json!({}),
            json!([]),
        );
        let paint = node(
            "ink",
            "linearGradient",
            json!({"id":"red","xlink:title":"ink"}),
            json!({}),
            json!([stop]),
        );
        let source = node("source", "svg", size.clone(), json!({}), json!([paint]));
        let draw = |props: Value, style: Value| {
            let leaf = node("leaf", "rect", props, style, json!([]));
            let group = node(
                "group",
                "g",
                json!({"fill":"url(#red)"}),
                json!({}),
                json!([leaf]),
            );
            let dest = node("dest", "svg", size.clone(), json!({}), json!([group]));
            undrawn(json!([source, dest]), true)
        };
        let rect = json!({"width":8,"height":8});
        let shown = draw(rect.clone(), json!({}));
        assert_eq!(shown.len(), 1, "{shown:?}");
        assert!(shown[0].contains("another drawing") && shown[0].contains("xlink:title"));
        assert!(draw(rect, json!({"visibility":"hidden"})).is_empty());
        for fill in ["none", "blue"] {
            assert!(
                draw(json!({"width":8,"height":8,"fill":fill}), json!({})).is_empty(),
                "{fill}"
            );
        }
    }

    #[test]
    fn hidden_bends_and_visible_short_siblings_do_not_use_an_external_middle_marker() {
        let size = json!({"width":32,"height":16});
        let dot = node(
            "dot",
            "rect",
            json!({"width":3,"height":3}),
            json!({}),
            json!([]),
        );
        let marker = node(
            "m",
            "marker",
            json!({"id":"tip","xlink:title":"refused"}),
            json!({}),
            json!([dot]),
        );
        let source = node("source", "svg", size.clone(), json!({}), json!([marker]));
        let draw = |style: Value, reverse: bool| {
            let short = node(
                "a",
                "polyline",
                json!({"points":"1,1 12,8","stroke":"red"}),
                json!({}),
                json!([]),
            );
            let bend = node(
                "b",
                "path",
                json!({"d":"M1 1H8V8","stroke":"red"}),
                style,
                json!([]),
            );
            let children = if reverse {
                json!([bend, short])
            } else {
                json!([short, bend])
            };
            let group = node(
                "g",
                "g",
                json!({"markerMid":"url(#tip)"}),
                json!({}),
                children,
            );
            let dest = node("dest", "svg", size.clone(), json!({}), json!([group]));
            undrawn(json!([source, dest]), true)
        };
        for reverse in [false, true] {
            let shown = draw(json!({}), reverse);
            assert_eq!(shown.len(), 1, "{shown:?}");
            assert!(shown[0].contains("another drawing") && shown[0].contains("xlink:title"));
            assert!(draw(json!({"visibility":"hidden"}), reverse).is_empty());
            assert!(draw(json!({"pathMarkerMid":"none"}), reverse).is_empty());
        }
    }
}
