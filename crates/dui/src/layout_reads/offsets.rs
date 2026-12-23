//! Proves the offset parent of an element and its distance to it.

use super::{context::Context, elements::horizontal_axis, proof::Proof, rects::EPSILON};
use dui_layout::BoxNode;

impl<'a> Context<'a> {
    /// CSSOM View §7. A proven normal-flow box can precede content that
    /// makes its ancestors' overall sizes unknown. In a static block chain
    /// only the identity of the offset parent and its origin are needed.
    /// Never promote the ancestors themselves to proven boxes.
    fn static_body_offset(&mut self, id: &str, node: &BoxNode) -> Option<(f64, f64)> {
        let chain = self.chain(id);
        let [.., body, root] = chain.as_slice() else {
            return None;
        };
        if chain.len() < 3
            || self.tag(root) != "html"
            || self.tag(body) != "body"
            || !horizontal_axis(&self.elements, id)
        {
            return None;
        }
        let zoom = self.effective_zoom(id)?;
        for current in &chain[..chain.len() - 2] {
            if current.as_str() != id && self.effective_zoom(current)? != zoom {
                return None;
            }
        }
        for current in &chain {
            if self.position(current) != "static"
                || self.display(current) != Some("block")
                || self.may_float(current)
                || self.may_scroll(current)
                || self.may_contain_positioned(current)
                || matches!(self.tag(current), "table" | "td" | "th")
                || self.local_proof(current).proof != Proof::Proven
            {
                return None;
            }
        }
        let origin = self.boxes.get(body)?;
        if (origin.x + origin.border.left).abs() > EPSILON
            || (origin.y + origin.border.top).abs() > EPSILON
        {
            return None;
        }
        Some((
            self.unscaled_rounded(id, node.x)?,
            self.unscaled_rounded(id, node.y)?,
        ))
    }

    /// `offsetLeft`/`offsetTop` (CSSOM View §7) when the offset parent and both boxes are
    /// proven; `None` otherwise.
    pub(super) fn offset_position(&mut self, id: &str, node: &BoxNode) -> Option<(f64, f64)> {
        let tag = self.tag(id);
        if tag.eq_ignore_ascii_case("body") {
            return Some((0.0, 0.0));
        }
        if self.fact(id).is_none_or(|fact| fact.moved) {
            return None;
        }
        let zoom = self.effective_zoom(id)?;
        let parent = self.elements.get(id).and_then(|entry| entry.parent.clone());
        let Some(mut ancestor) = parent else {
            // The root element has no offset parent: its position relative to the initial
            // containing block.
            return Some((
                self.unscaled_rounded(id, node.x)?,
                self.unscaled_rounded(id, node.y)?,
            ));
        };
        let own_position = self.position(id);
        if own_position == "fixed" {
            // No offset parent unless an ancestor contains fixed descendants.
            loop {
                self.proven_box(&ancestor)?;
                if self.may_contain_positioned(&ancestor) {
                    return None;
                }
                match self
                    .elements
                    .get(&ancestor)
                    .and_then(|entry| entry.parent.clone())
                {
                    Some(next) => ancestor = next,
                    None => {
                        return Some((
                            self.unscaled_rounded(id, node.x)?,
                            self.unscaled_rounded(id, node.y)?,
                        ));
                    }
                }
            }
        }
        let offset_parent = loop {
            let Some(ancestor_box) = self.proven_box(&ancestor) else {
                return self.static_body_offset(id, node);
            };
            let ancestor_tag = self.tag(&ancestor);
            // CSSOM View §7: the nearest ancestor with a different effective zoom is an
            // offset parent even when it is otherwise static.
            if self.effective_zoom(&ancestor)? != zoom {
                break (ancestor_box, false);
            }
            // A positioned ancestor is the offset parent whatever else it is; a static one
            // that may contain positioned descendants by other means could be too.
            if self.position(&ancestor) != "static" {
                break (ancestor_box, false);
            }
            if self.may_contain_positioned(&ancestor) {
                return None;
            }
            if ancestor_tag.eq_ignore_ascii_case("body") {
                break (ancestor_box, true);
            }
            if own_position == "static"
                && ["td", "th", "table"]
                    .iter()
                    .any(|candidate| ancestor_tag.eq_ignore_ascii_case(candidate))
            {
                break (ancestor_box, false);
            }
            ancestor = self
                .elements
                .get(&ancestor)
                .and_then(|entry| entry.parent.clone())?;
        };
        let (parent_box, static_body) = offset_parent;
        let origin_x = parent_box.x + parent_box.border.left;
        let origin_y = parent_box.y + parent_box.border.top;
        // A static body offset parent is measured from the initial containing block in
        // engines; answer only when that agrees with its padding edge.
        if static_body && (origin_x.abs() > EPSILON || origin_y.abs() > EPSILON) {
            return None;
        }
        Some((
            self.unscaled_rounded(id, node.x - origin_x)?,
            self.unscaled_rounded(id, node.y - origin_y)?,
        ))
    }
}

#[cfg(test)]
mod tests {
    use crate::layout_reads::{
        indexing::measurement_elements_with_report,
        measurement_boxes,
        tests::{display, element, keyword_style, metric, number_style, test_box, xpath},
    };
    use dui_core::source_model as sm;
    use dui_layout::{BoxTree, LayoutFacts, NodeLayoutFacts};
    use std::collections::BTreeMap;

    #[test]
    fn will_change_on_an_ancestor_leaves_the_offset_parent_unproven() {
        // Chrome 159, `<body style="margin:0"><div style="height:100px"></div><div
        // style="will-change:transform;padding-top:10px"><div id=t style="height:20px">`:
        // `t.offsetTop` is 10 against the will-change div, not 110 against body. With
        // `will-change: opacity` it is 110.
        use sm::StyleProperty as P;
        let run = |will_change: &str| {
            let mut target = element("t", "div", Vec::new());
            xpath(&mut target, "/html[1]/body[1]/div[2]/div[1]");
            display(&mut target, "block");
            let mut holder = element("holder", "div", vec![sm::Node::Element(target)]);
            xpath(&mut holder, "/html[1]/body[1]/div[2]");
            display(&mut holder, "block");
            keyword_style(&mut holder, P::WillChange, "will-change", will_change);
            let mut spacer = element("spacer", "div", Vec::new());
            xpath(&mut spacer, "/html[1]/body[1]/div[1]");
            display(&mut spacer, "block");
            let mut body = element(
                "body",
                "body",
                vec![sm::Node::Element(spacer), sm::Node::Element(holder)],
            );
            xpath(&mut body, "/html[1]/body[1]");
            display(&mut body, "block");
            let mut html = element("html", "html", vec![sm::Node::Element(body)]);
            xpath(&mut html, "/html[1]");
            display(&mut html, "block");
            let root = sm::Node::Element(html);
            let target_box = test_box("t", "div", 0.0, 110.0, 200.0, 20.0, Vec::new());
            let holder_box = test_box("holder", "div", 0.0, 100.0, 200.0, 30.0, vec![target_box]);
            let spacer_box = test_box("spacer", "div", 0.0, 0.0, 200.0, 100.0, Vec::new());
            let body_box = test_box(
                "body",
                "body",
                0.0,
                0.0,
                200.0,
                130.0,
                vec![spacer_box, holder_box],
            );
            let html_box = test_box("html", "html", 0.0, 0.0, 200.0, 130.0, vec![body_box]);
            let tree = BoxTree {
                component: "html".to_owned(),
                viewport: dui_layout::Size2 {
                    width: 200.0,
                    height: 200.0,
                },
                root: html_box,
            };
            let fact = || NodeLayoutFacts {
                display: Some("block".to_owned()),
                effective_zoom: Some(1.0),
                ..Default::default()
            };
            let facts = LayoutFacts::from(
                ["html", "body", "spacer", "holder", "t"].map(|id| (id.to_owned(), fact())),
            );
            let (boxes, _) = measurement_boxes(
                measurement_elements_with_report(&root, None, None, None),
                &tree,
                &facts,
                &BTreeMap::new(),
                true,
                None,
                &Default::default(),
            );
            boxes
                .get("/html[1]/body[1]/div[2]/div[1]")
                .and_then(|read| read.get("offsetTop").cloned())
        };
        assert_eq!(run("opacity").and_then(|value| value.as_f64()), Some(110.0));
        assert_eq!(run("transform"), None);
    }

    #[test]
    fn a_different_effective_zoom_makes_the_nearest_ancestor_the_offset_parent() {
        use sm::StyleProperty as P;
        let mut child = element("child", "div", Vec::new());
        xpath(&mut child, "/html[1]/body[1]/div[1]/div[1]");
        display(&mut child, "block");
        number_style(&mut child, P::Zoom, "zoom", 4.0);
        let mut parent = element("parent", "div", vec![sm::Node::Element(child)]);
        xpath(&mut parent, "/html[1]/body[1]/div[1]");
        display(&mut parent, "block");
        number_style(&mut parent, P::Zoom, "zoom", 2.0);
        let mut body = element("body", "body", vec![sm::Node::Element(parent)]);
        xpath(&mut body, "/html[1]/body[1]");
        display(&mut body, "block");
        let mut html = element("html", "html", vec![sm::Node::Element(body)]);
        xpath(&mut html, "/html[1]");
        display(&mut html, "block");
        let root = sm::Node::Element(html);
        let child_box = test_box("child", "div", 60.0, 50.0, 80.0, 20.0, Vec::new());
        let parent_box = test_box("parent", "div", 20.0, 20.0, 200.0, 100.0, vec![child_box]);
        let body_box = test_box("body", "body", 0.0, 0.0, 200.0, 200.0, vec![parent_box]);
        let html_box = test_box("html", "html", 0.0, 0.0, 200.0, 200.0, vec![body_box]);
        let tree = BoxTree {
            component: "html".to_owned(),
            viewport: dui_layout::Size2 {
                width: 200.0,
                height: 200.0,
            },
            root: html_box,
        };
        let zoomed_fact = |zoom: f64| NodeLayoutFacts {
            display: Some("block".to_owned()),
            effective_zoom: Some(zoom),
            ..Default::default()
        };
        let facts = LayoutFacts::from([
            ("html".to_owned(), zoomed_fact(1.0)),
            ("body".to_owned(), zoomed_fact(1.0)),
            ("parent".to_owned(), zoomed_fact(2.0)),
            ("child".to_owned(), zoomed_fact(4.0)),
        ]);
        let (boxes, unresolved) = measurement_boxes(
            measurement_elements_with_report(&root, None, None, None),
            &tree,
            &facts,
            &BTreeMap::new(),
            true,
            None,
            &Default::default(),
        );
        assert!(unresolved.is_empty(), "{unresolved:?}");
        let child = &boxes["/html[1]/body[1]/div[1]/div[1]"];
        assert_eq!(metric(child, "offsetLeft"), 10.0);
        assert_eq!(metric(child, "offsetTop"), 8.0);
    }
}
