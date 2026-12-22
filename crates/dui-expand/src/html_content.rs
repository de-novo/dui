//! Content that HTML adds to an element that lacks it.

use dui_core::source_model as sm;

/// The words Chrome shows where a `<details>` has no summary (HTML §4.11.1 leaves the text
/// to the user agent).
const DETAILS: &str = "Details";

/// Adds the summary of every `<details>` without one, so that style sheets, markers and
/// layout treat it as they do a written one.
pub(crate) fn complete(node: &mut sm::Node) {
    match node {
        sm::Node::Element(element) => {
            for child in &mut element.children {
                complete(child);
            }
            let written = |child: &sm::Node| match child {
                sm::Node::Element(child) => child.tag == "summary",
                sm::Node::Text(_) => false,
                // What such a child draws is not known here.
                sm::Node::Fragment(_)
                | sm::Node::Layer(_)
                | sm::Node::Instance(_)
                | sm::Node::Branch(_)
                | sm::Node::List(_)
                | sm::Node::Outlet(_)
                | sm::Node::RenderFunction(_)
                | sm::Node::Invoke(_)
                | sm::Node::CreateElement(_)
                | sm::Node::Placeholder(_) => true,
            };
            if element.tag == "details"
                && element.module.is_none()
                && !element.children.iter().any(written)
            {
                let id = format!("{}/summary", element.id);
                let text = sm::Node::Text(sm::Text {
                    id: format!("{id}/text"),
                    parts: vec![sm::Expr::Literal {
                        value: DETAILS.into(),
                    }],
                    location: element.location.clone(),
                });
                let summary = crate::cascade::plain_element(
                    id,
                    "summary",
                    element.location.clone(),
                    vec![text],
                );
                element.children.insert(0, sm::Node::Element(summary));
            }
        }
        sm::Node::Fragment(fragment) => fragment.children.iter_mut().for_each(complete),
        sm::Node::Layer(layer) => layer.children.iter_mut().for_each(complete),
        sm::Node::Text(_)
        | sm::Node::Instance(_)
        | sm::Node::Branch(_)
        | sm::Node::List(_)
        | sm::Node::Outlet(_)
        | sm::Node::RenderFunction(_)
        | sm::Node::Invoke(_)
        | sm::Node::CreateElement(_)
        | sm::Node::Placeholder(_) => {}
    }
}

/// Set on the element that has the focus when the page is shown. An executed app reports the
/// same prop for `document.activeElement`.
pub(crate) const FOCUSED_PROP: &str = "data-dui-control-focused";

/// Marks the element that takes the focus with the page (HTML §6.6.7): the first one in the
/// tree with `autofocus` that can have it.
pub(crate) fn mark_focus(root: &mut sm::Node) {
    mark(root, false);
}

/// Whether the search is over.
fn mark(node: &mut sm::Node, disabled: bool) -> bool {
    match node {
        sm::Node::Element(element) => {
            let has = |names: &[&str]| {
                element.module.is_none()
                    && names.iter().any(|name| match element.props.get(*name) {
                        Some(sm::Expr::Literal { value }) => !matches!(
                            value,
                            serde_json::Value::Bool(false) | serde_json::Value::Null
                        ),
                        Some(_) | None => false,
                    })
            };
            if has(&["hidden", "inert"]) {
                return false;
            }
            let off = disabled || has(&["disabled"]);
            if !off && has(&["autofocus", "autoFocus"]) {
                element.props.insert(
                    FOCUSED_PROP.into(),
                    sm::Expr::Literal {
                        value: "true".into(),
                    },
                );
                return true;
            }
            let inside = disabled || off && element.tag == "fieldset";
            element.children.iter_mut().any(|child| mark(child, inside))
        }
        sm::Node::Fragment(fragment) => fragment
            .children
            .iter_mut()
            .any(|child| mark(child, disabled)),
        sm::Node::Layer(layer) => layer.children.iter_mut().any(|child| mark(child, disabled)),
        sm::Node::Text(_)
        | sm::Node::Instance(_)
        | sm::Node::Branch(_)
        | sm::Node::List(_)
        | sm::Node::Outlet(_)
        | sm::Node::RenderFunction(_)
        | sm::Node::Invoke(_)
        | sm::Node::CreateElement(_)
        | sm::Node::Placeholder(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_element_that_can_have_it_takes_the_focus() {
        let input = |id: &str, props: &[&str]| {
            let mut element =
                crate::cascade::plain_element(id.into(), "input", location(), Vec::new());
            for name in props {
                let value = sm::Expr::Literal { value: "".into() };
                element.props.insert((*name).into(), value);
            }
            sm::Node::Element(element)
        };
        let children = vec![
            input("a", &[]),
            input("b", &["autofocus", "disabled"]),
            input("c", &["autofocus"]),
            input("d", &["autofocus"]),
        ];
        let mut root = sm::Node::Element(crate::cascade::plain_element(
            "root".into(),
            "div",
            location(),
            children,
        ));
        mark_focus(&mut root);
        let sm::Node::Element(root) = root else {
            panic!("an element");
        };
        let focused = root.children.iter().filter_map(|child| match child {
            sm::Node::Element(child) => child
                .props
                .contains_key(FOCUSED_PROP)
                .then_some(child.id.as_str()),
            _ => None,
        });
        assert_eq!(focused.collect::<Vec<_>>(), ["c"]);
    }

    fn location() -> sm::Location {
        serde_json::from_str(r#"{"file":"a.html","line":1,"column":1,"start":0,"end":1}"#)
            .expect("location")
    }

    #[test]
    fn a_details_element_without_a_summary_has_the_one_of_the_browser() {
        let details = |children| {
            let element =
                crate::cascade::plain_element("d".into(), "details", location(), children);
            sm::Node::Element(element)
        };
        let mut bare = details(Vec::new());
        complete(&mut bare);
        let sm::Node::Element(bare) = &bare else {
            panic!("element")
        };
        let [sm::Node::Element(summary)] = bare.children.as_slice() else {
            panic!("one summary")
        };
        assert_eq!(
            (summary.tag.as_str(), summary.id.as_str()),
            ("summary", "d/summary")
        );
        assert!(matches!(
            summary.children.as_slice(),
            [sm::Node::Text(text)]
                if text.parts == [sm::Expr::Literal { value: "Details".into() }]
        ));
        let own = crate::cascade::plain_element("s".into(), "summary", location(), Vec::new());
        let mut written = details(vec![sm::Node::Element(own)]);
        let before = written.clone();
        complete(&mut written);
        assert_eq!(written, before);
    }
}
