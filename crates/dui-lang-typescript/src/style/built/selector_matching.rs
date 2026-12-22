//! Owns whether a selector matches an element with its known ancestors.

use super::static_ancestors::StaticAncestor;
use dui_core::source_model as m;
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

#[derive(Clone, Copy, Eq, PartialEq)]
enum SelectorState {
    No,
    Maybe,
    Yes,
}

impl SelectorState {
    fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::No, _) | (_, Self::No) => Self::No,
            (Self::Yes, Self::Yes) => Self::Yes,
            _ => Self::Maybe,
        }
    }

    fn or(self, other: Self) -> Self {
        match (self, other) {
            (Self::Yes, _) | (_, Self::Yes) => Self::Yes,
            (Self::No, Self::No) => Self::No,
            _ => Self::Maybe,
        }
    }

    fn not(self) -> Self {
        match self {
            Self::Yes => Self::No,
            Self::No => Self::Yes,
            Self::Maybe => Self::Maybe,
        }
    }
}

#[derive(Clone)]
struct SelectorElementEvidence {
    tag: String,
    classes: BTreeSet<String>,
    classes_open: bool,
    attrs: BTreeMap<String, Option<String>>,
    attrs_open: bool,
    first_child: Option<bool>,
    last_child: Option<bool>,
}

fn scalar_attribute_text(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(value) => Some(value.clone()),
        serde_json::Value::Number(value) => Some(value.to_string()),
        serde_json::Value::Bool(true) => Some(String::new()),
        serde_json::Value::Bool(false) => Some("false".into()),
        _ => None,
    }
}

fn target_selector_element(
    classes: Option<&str>,
    el: &m::Element,
    spread: bool,
) -> SelectorElementEvidence {
    let mut attrs = BTreeMap::new();
    for (name, expr) in &el.props {
        if matches!(name.as_str(), "children" | "style" | "className" | "class")
            || name.starts_with("on")
            || name.starts_with("...")
        {
            continue;
        }
        let name = if name == "htmlFor" { "for" } else { name };
        match expr {
            m::Expr::Literal { value } => {
                if !value.is_null() {
                    attrs.insert(
                        name.to_owned(),
                        Some(scalar_attribute_text(value).unwrap_or_else(|| value.to_string())),
                    );
                }
            }
            _ => {
                attrs.insert(name.to_owned(), None);
            }
        }
    }
    SelectorElementEvidence {
        tag: el.tag.clone(),
        classes: classes
            .unwrap_or("")
            .split_ascii_whitespace()
            .map(str::to_owned)
            .collect(),
        classes_open: classes.is_none(),
        attrs,
        attrs_open: spread,
        first_child: None,
        last_child: None,
    }
}

fn ancestor_selector_element(ancestor: &StaticAncestor) -> SelectorElementEvidence {
    SelectorElementEvidence {
        tag: ancestor.tag.clone(),
        classes: ancestor
            .classes
            .as_deref()
            .unwrap_or("")
            .split_ascii_whitespace()
            .map(str::to_owned)
            .collect(),
        classes_open: ancestor.classes.is_none(),
        attrs: BTreeMap::new(),
        attrs_open: true,
        first_child: ancestor.first_child,
        last_child: ancestor.last_child,
    }
}

fn attribute_state(
    element: &SelectorElementEvidence,
    selector: &m::CssAttributeSelector,
) -> SelectorState {
    let actual = if selector.name == "class" {
        if element.classes.is_empty() {
            if element.classes_open {
                return SelectorState::Maybe;
            }
            None
        } else {
            Some(
                element
                    .classes
                    .iter()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" "),
            )
        }
    } else {
        match element.attrs.get(&selector.name) {
            Some(Some(value)) => Some(value.clone()),
            Some(None) => return SelectorState::Maybe,
            None => None,
        }
    };
    let Some(actual) = actual else {
        return if element.attrs_open {
            SelectorState::Maybe
        } else {
            SelectorState::No
        };
    };
    let Some(operator) = selector.operator else {
        return SelectorState::Yes;
    };
    let expected = selector.value.as_deref().unwrap_or("");
    let (actual_text, expected_text) = if selector.case_insensitive {
        (actual.to_ascii_lowercase(), expected.to_ascii_lowercase())
    } else {
        (actual, expected.to_owned())
    };
    let matched = match operator {
        m::CssAttributeOperator::Equals => actual_text == expected_text,
        m::CssAttributeOperator::Includes => {
            !expected_text.is_empty()
                && actual_text
                    .split_ascii_whitespace()
                    .any(|part| part == expected_text)
        }
        m::CssAttributeOperator::DashMatch => {
            actual_text == expected_text
                || actual_text
                    .strip_prefix(&expected_text)
                    .is_some_and(|rest| rest.starts_with('-'))
        }
        m::CssAttributeOperator::Prefix => {
            !expected_text.is_empty() && actual_text.starts_with(&expected_text)
        }
        m::CssAttributeOperator::Suffix => {
            !expected_text.is_empty() && actual_text.ends_with(&expected_text)
        }
        m::CssAttributeOperator::Substring => {
            !expected_text.is_empty() && actual_text.contains(&expected_text)
        }
    };
    if matched {
        SelectorState::Yes
    } else {
        SelectorState::No
    }
}

fn presence_attribute_state(element: &SelectorElementEvidence, name: &str) -> SelectorState {
    attribute_state(
        element,
        &m::CssAttributeSelector {
            name: name.into(),
            operator: None,
            value: None,
            case_insensitive: false,
        },
    )
}

fn autofocus_evidence_state(element: &SelectorElementEvidence) -> SelectorState {
    presence_attribute_state(element, "autofocus")
        .or(presence_attribute_state(element, "autoFocus"))
}

fn match_selector_pseudo(
    pseudo: &m::CssPseudoClass,
    chain: &[SelectorElementEvidence],
    position: usize,
    complete: bool,
    depth: usize,
) -> SelectorState {
    if pseudo.element
        || matches!(
            pseudo.name.as_str(),
            "before" | "after" | "first-line" | "first-letter" | "selection" | "backdrop"
        )
    {
        return SelectorState::No;
    }
    let element = &chain[position];
    match pseudo.name.as_str() {
        "host" => SelectorState::No,
        "focus" => autofocus_evidence_state(element),
        "focus-visible" => match autofocus_evidence_state(element) {
            SelectorState::No => SelectorState::No,
            _ => SelectorState::Maybe,
        },
        "focus-within" => SelectorState::Maybe,
        "hover" | "active" | "target" | "visited" | "link" => SelectorState::No,
        "user-invalid" | "user-valid" | "-moz-ui-invalid" | "-moz-ui-valid" => SelectorState::No,
        "root" => {
            if element.tag.eq_ignore_ascii_case("html") {
                SelectorState::Yes
            } else {
                SelectorState::No
            }
        }
        "first-child" | "last-child" => {
            let edge = if pseudo.name == "first-child" {
                element.first_child
            } else {
                element.last_child
            };
            match edge {
                Some(true) => SelectorState::Yes,
                Some(false) => SelectorState::No,
                None => SelectorState::Maybe,
            }
        }
        "only-child" => {
            let first = match element.first_child {
                Some(true) => SelectorState::Yes,
                Some(false) => SelectorState::No,
                None => SelectorState::Maybe,
            };
            let last = match element.last_child {
                Some(true) => SelectorState::Yes,
                Some(false) => SelectorState::No,
                None => SelectorState::Maybe,
            };
            first.and(last)
        }
        "disabled" | "enabled" => {
            let disabled = presence_attribute_state(element, "disabled");
            let supported = matches!(
                element.tag.as_str(),
                "button" | "input" | "select" | "textarea" | "option" | "optgroup" | "fieldset"
            );
            let state = if supported {
                disabled
            } else {
                SelectorState::No
            };
            if pseudo.name == "disabled" {
                state
            } else {
                state.not()
            }
        }
        "checked" => presence_attribute_state(element, "checked"),
        "is" | "where" => {
            if pseudo.selectors.is_empty() {
                return SelectorState::Maybe;
            }
            pseudo
                .selectors
                .iter()
                .fold(SelectorState::No, |state, selector| {
                    state.or(match_selector_complex(
                        selector,
                        chain,
                        position,
                        complete,
                        depth + 1,
                    ))
                })
        }
        "not" => {
            if pseudo.selectors.is_empty() {
                return SelectorState::Maybe;
            }
            pseudo
                .selectors
                .iter()
                .fold(SelectorState::No, |state, selector| {
                    state.or(match_selector_complex(
                        selector,
                        chain,
                        position,
                        complete,
                        depth + 1,
                    ))
                })
                .not()
        }
        "has" => SelectorState::Maybe,
        _ => SelectorState::Maybe,
    }
}

fn match_selector_compound(
    compound: &m::CssSelectorCompound,
    chain: &[SelectorElementEvidence],
    position: usize,
    complete: bool,
    depth: usize,
) -> SelectorState {
    if depth > 24 {
        return SelectorState::Maybe;
    }
    let element = &chain[position];
    let mut result = SelectorState::Yes;
    if let Some(tag) = &compound.tag {
        result = result.and(if element.tag.eq_ignore_ascii_case(tag) {
            SelectorState::Yes
        } else {
            SelectorState::No
        });
    }
    for class in &compound.classes {
        result = result.and(if element.classes.contains(class) {
            SelectorState::Yes
        } else if element.classes_open {
            SelectorState::Maybe
        } else {
            SelectorState::No
        });
    }
    for id in &compound.ids {
        result = result.and(attribute_state(
            element,
            &m::CssAttributeSelector {
                name: "id".into(),
                operator: Some(m::CssAttributeOperator::Equals),
                value: Some(id.clone()),
                case_insensitive: false,
            },
        ));
    }
    for attribute in &compound.attributes {
        result = result.and(attribute_state(element, attribute));
    }
    for pseudo in &compound.pseudo_classes {
        result = result.and(match_selector_pseudo(
            pseudo,
            chain,
            position,
            complete,
            depth + 1,
        ));
    }
    result
}

fn match_selector_left(
    selector: &m::CssSelectorAst,
    chain: &[SelectorElementEvidence],
    complete: bool,
    compound_index: usize,
    ancestor_start: usize,
    depth: usize,
) -> SelectorState {
    if depth > 24 {
        return SelectorState::Maybe;
    }
    let Some(combinator) = selector.combinators.get(compound_index).copied() else {
        return SelectorState::Maybe;
    };
    let compound = &selector.compounds[compound_index];
    let rest = |position: usize,
                chain: &[SelectorElementEvidence],
                complete: bool,
                depth: usize|
     -> SelectorState {
        if compound_index == 0 {
            SelectorState::Yes
        } else {
            match_selector_left(
                selector,
                chain,
                complete,
                compound_index - 1,
                position + 1,
                depth + 1,
            )
        }
    };
    match combinator {
        m::CssCombinator::Child => {
            if ancestor_start >= chain.len() {
                return if complete {
                    SelectorState::No
                } else {
                    SelectorState::Maybe
                };
            }
            let position = ancestor_start;
            let own = match_selector_compound(compound, chain, position, complete, depth + 1);
            if own == SelectorState::No {
                return SelectorState::No;
            }
            own.and(rest(position, chain, complete, depth + 1))
        }
        m::CssCombinator::Descendant => {
            let mut result = SelectorState::No;
            for position in ancestor_start..chain.len() {
                let own = match_selector_compound(compound, chain, position, complete, depth + 1);
                if own == SelectorState::No {
                    continue;
                }
                result = result.or(own.and(rest(position, chain, complete, depth + 1)));
                if result == SelectorState::Yes {
                    break;
                }
            }
            if result != SelectorState::Yes && !complete {
                result = result.or(SelectorState::Maybe);
            }
            result
        }
        m::CssCombinator::AdjacentSibling | m::CssCombinator::GeneralSibling => {
            SelectorState::Maybe
        }
    }
}

fn match_selector_complex(
    selector: &m::CssSelectorAst,
    chain: &[SelectorElementEvidence],
    position: usize,
    complete: bool,
    depth: usize,
) -> SelectorState {
    if depth > 24 || selector.parse_error || selector.compounds.is_empty() {
        return SelectorState::Maybe;
    }
    let own = match_selector_compound(
        selector
            .compounds
            .last()
            .expect("nonempty selector has a subject"),
        chain,
        position,
        complete,
        depth + 1,
    );
    if own == SelectorState::No || selector.compounds.len() == 1 {
        return own;
    }
    let rest = match_selector_left(
        selector,
        chain,
        complete,
        selector.compounds.len() - 2,
        position + 1,
        depth + 1,
    );
    own.and(rest)
}

type ParsedSelector = (m::CssSelectorAst, [u32; 3]);

thread_local! {
    static PARSED_SELECTORS: RefCell<BTreeMap<String, Rc<ParsedSelector>>> =
        const { RefCell::new(BTreeMap::new()) };
}

fn parsed_selector(sel: &str) -> Rc<ParsedSelector> {
    PARSED_SELECTORS.with(|cache| {
        if let Some(parsed) = cache.borrow().get(sel) {
            return parsed.clone();
        }
        let (ast, specificity, _) = dui_css::parse_selector(sel);
        let parsed = Rc::new((ast, specificity));
        cache.borrow_mut().insert(sel.to_owned(), parsed.clone());
        parsed
    })
}

fn packed_specificity(parts: [u32; 3]) -> u32 {
    parts[0]
        .saturating_mul(1024 * 1024)
        .saturating_add(parts[1].saturating_mul(1024))
        .saturating_add(parts[2])
}

pub(super) fn parsed_selector_specificity(sel: &str) -> Option<u32> {
    let (ast, specificity) = &*parsed_selector(sel);
    (!ast.parse_error).then_some(packed_specificity(*specificity))
}

pub(super) fn contextual_specificity_in_chain(
    sel: &str,
    classes: Option<&str>,
    el: &m::Element,
    spread: bool,
    ancestors: &[StaticAncestor],
    ancestors_complete: bool,
) -> Option<Option<u32>> {
    let (ast, specificity) = &*parsed_selector(sel);
    if ast.parse_error {
        return None;
    }
    let mut chain = vec![target_selector_element(classes, el, spread)];
    chain.extend(ancestors.iter().map(ancestor_selector_element));
    match match_selector_complex(ast, &chain, 0, ancestors_complete, 0) {
        SelectorState::Yes => Some(Some(packed_specificity(*specificity))),
        SelectorState::No => Some(None),
        SelectorState::Maybe => None,
    }
}

#[cfg(test)]
mod tests {
    use super::contextual_specificity_in_chain;
    use crate::style::built::static_ancestors::static_ancestors;
    use crate::style::built::test_support::{apply_built, bare_element, find_open, parse_tsx};
    use crate::syntax::{File, children};
    use dui_core::source_model as m;
    use tree_sitter::Node as Ast;

    fn contextual_specificity(
        sel: &str,
        classes: Option<&str>,
        el: &m::Element,
        file: &File,
        open: Ast<'_>,
    ) -> Option<Option<u32>> {
        let (ancestors, complete) = static_ancestors(file, open);
        let spread = children(open).iter().any(|n| n.kind() == "jsx_expression");
        contextual_specificity_in_chain(sel, classes, el, spread, &ancestors, complete)
    }

    #[test]
    fn proves_descendant_and_child_combinators_from_static_ancestors() {
        let file = parse_tsx(
            r#"export function A() {
                return <main className="shell"><section className="panel"><div className="diff-toolbar-title"><h2>Hi</h2></div></section></main>;
            }"#,
        );
        let open = find_open(&file, file.tree.root_node(), "h2").expect("h2");
        let el = bare_element("h2");
        let result = |selector| contextual_specificity(selector, Some(""), &el, &file, open);
        assert_eq!(result(".diff-toolbar-title h2"), Some(Some(1025)));
        assert_eq!(result(".shell .diff-toolbar-title h2"), Some(Some(2049)));
        assert_eq!(result(".shell > section h2"), Some(Some(1026)));
        assert_eq!(result("section.panel h2"), Some(Some(1026)));
        assert_eq!(result(".diff-toolbar-title > h2"), Some(Some(1025)));
        assert_eq!(result(".panel > h2"), Some(None));
        assert_eq!(result(".missing h2"), None);
    }

    #[test]
    fn descendant_matching_backtracks_to_a_farther_candidate() {
        let file = parse_tsx(
            r#"export function A() {
                return <main className="a"><div className="b"><section><div className="b"><span /></div></section></div></main>;
            }"#,
        );
        let open = find_open(&file, file.tree.root_node(), "span").expect("span");
        let el = bare_element("span");
        assert_eq!(
            contextual_specificity(".a > .b span", Some(""), &el, &file, open),
            Some(Some(2049))
        );
    }

    #[test]
    fn follows_directly_embedded_list_templates_to_their_jsx_parent() {
        let file = parse_tsx(
            r#"export function A({ items }: { items: string[] }) {
                return <ul className="panel">{items.map((item) => <li key={item}>{item}</li>)}</ul>;
            }"#,
        );
        let open = find_open(&file, file.tree.root_node(), "li").expect("li");
        let el = bare_element("li");
        assert_eq!(
            contextual_specificity(".panel li", Some(""), &el, &file, open),
            Some(Some(1025))
        );
        assert_eq!(
            contextual_specificity(".panel > li", Some(""), &el, &file, open),
            Some(Some(1025))
        );
    }

    #[test]
    fn keeps_dynamic_ancestors_siblings_and_has_unknown() {
        let dynamic = parse_tsx(
            r#"export function A({ x }: { x: string }) {
                return <div className={x}><span /></div>;
            }"#,
        );
        let open = find_open(&dynamic, dynamic.tree.root_node(), "span").expect("span");
        let el = bare_element("span");
        assert_eq!(
            contextual_specificity("div span", Some(""), &el, &dynamic, open),
            None
        );

        let component = parse_tsx(
            r#"export function B() {
                return <Button className="foo"><svg /></Button>;
            }"#,
        );
        let open = find_open(&component, component.tree.root_node(), "svg").expect("svg");
        let el = bare_element("svg");
        for selector in [".foo svg", ".foo + svg", ".foo ~ svg", ".foo:has(svg) svg"] {
            assert_eq!(
                contextual_specificity(selector, Some(""), &el, &component, open),
                None,
                "{selector} must stay unknown"
            );
        }
    }

    #[test]
    fn proves_escaped_tailwind_child_variants() {
        let file = parse_tsx(
            r#"export function A() {
                return <div className="[&>*]:shrink-0"><span /></div>;
            }"#,
        );
        let open = find_open(&file, file.tree.root_node(), "span").expect("span");
        let el = bare_element("span");
        assert_eq!(
            contextual_specificity(r".\[\&\>\*\]\:shrink-0>*", Some(""), &el, &file, open),
            Some(Some(1024))
        );
        assert_eq!(dui_css::value::css_ident(r"\31 23"), Some("123".into()));
        assert_eq!(
            dui_css::value::css_ident(r"\000026mic"),
            Some("&mic".into())
        );

        let el = apply_built(
            r".\[\&\>\*\]\:shrink-0>*{flex-shrink:0}",
            r#"export function A() {
                return <div className="[&>*]:shrink-0"><span /></div>;
            }"#,
            "span",
            Some(""),
        );
        let shrink = el
            .style
            .iter()
            .find(|d| d.property == dui_core::source_model::StyleProperty::Shrink)
            .map(|d| &d.value);
        assert!(matches!(
            shrink,
            Some(dui_core::source_model::StyleValue::Number { value }) if *value == 0.
        ));
    }

    #[test]
    fn component_boundaries_keep_negative_descendant_proofs_unknown() {
        let component = parse_tsx(
            r#"export function A() {
                return <div><span /></div>;
            }"#,
        );
        let open = find_open(&component, component.tree.root_node(), "span").expect("span");
        let el = bare_element("span");
        assert_eq!(
            contextual_specificity(".missing span", Some(""), &el, &component, open),
            None
        );

        let nested = parse_tsx(
            r#"export function B() {
                return <Button><span /></Button>;
            }"#,
        );
        let open = find_open(&nested, nested.tree.root_node(), "span").expect("span");
        assert_eq!(
            contextual_specificity(".missing span", Some(""), &el, &nested, open),
            None
        );
    }

    #[test]
    fn document_root_chain_allows_negative_descendant_proofs() {
        let document = parse_tsx(
            r#"export function Document() {
                return <html><body><div><span /></div></body></html>;
            }"#,
        );
        let open = find_open(&document, document.tree.root_node(), "span").expect("span");
        let el = bare_element("span");
        assert_eq!(
            contextual_specificity(".missing span", Some(""), &el, &document, open),
            Some(None)
        );
    }

    #[test]
    fn root_theme_context_keeps_descendant_outcome_unknown() {
        let file = parse_tsx(
            r#"export function A() {
                return <main><span className="x" /></main>;
            }"#,
        );
        let open = find_open(&file, file.tree.root_node(), "span").expect("span");
        let el = bare_element("span");
        assert_eq!(
            contextual_specificity(".dark .x", Some("x"), &el, &file, open),
            None
        );

        let body_root = parse_tsx(
            r#"export function Document() {
                return <body><span className="x" /></body>;
            }"#,
        );
        let open = find_open(&body_root, body_root.tree.root_node(), "span").expect("span");
        assert_eq!(
            contextual_specificity(".dark .x", Some("x"), &el, &body_root, open),
            None
        );
    }
}
