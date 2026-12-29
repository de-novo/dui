//! Whether what changed in a document can have started a CSS transition that places a box.
//!
//! A transition starts only when a computed value differs between two style change events,
//! and a created, changed or canceled animation makes no such difference (CSS Transitions 1
//! §3, "after-change style"). While one runs, boxes are at places that the layout does not
//! know, and it stands above an animation (CSS Cascade 5 §6.1). The worker names what changed
//! since the scripts began. When no style that places a box can depend on one of the names,
//! every such value is the one from the first style, on every element.

use std::collections::BTreeSet;

use dui_core::source_model as sm;

use super::animation::{is_animation_property, unprefixed};

/// The names from the worker, `rules/rectangles/changes.rs` of `browserless-execute`.
pub struct DocumentChanges {
    focus: bool,
    controls: bool,
    structure: bool,
    sheets: bool,
    classes: BTreeSet<String>,
    attributes: BTreeSet<String>,
    styles: Vec<String>,
}

impl DocumentChanges {
    /// `None` for a log in another form, which proves nothing.
    pub fn parse(log: &str) -> Option<Self> {
        let mut parts = log.split('\0');
        let states = u8::from_str_radix(parts.next()?, 16).ok()?;
        let mut changes = Self {
            focus: states & 1 != 0,
            controls: states & 2 != 0,
            structure: states & 4 != 0,
            sheets: states & 8 != 0,
            classes: BTreeSet::new(),
            attributes: BTreeSet::new(),
            styles: Vec::new(),
        };
        for entry in parts {
            if let Some(class) = entry.strip_prefix('.') {
                changes.classes.insert(class.to_owned());
            } else if let Some(name) = entry.strip_prefix('@') {
                changes.attributes.insert(name.to_ascii_lowercase());
            } else {
                changes.styles.push(entry.strip_prefix('=')?.to_owned());
            }
        }
        Some(changes)
    }

    pub(super) fn start_no_transition(&self, table: &sm::BuiltCssCascade) -> bool {
        !self.sheets
            && table.unknown_sheets.is_empty()
            && self.attributes.iter().all(|name| plain_attribute(name))
            && self.styles.iter().all(|text| places_nothing(text))
            && !table.rules.iter().any(|rule| self.reaches(rule))
    }

    /// Whether a rule that places boxes can match other elements than at the first style, or
    /// give them another value.
    fn reaches(&self, rule: &sm::BuiltCssRule) -> bool {
        let unread = |limit: &String| {
            !(limit == "general-sibling-combinator" || limit.starts_with("pseudo-element::"))
        };
        // Declarations of such a rule can be missing here.
        if rule
            .match_limits
            .iter()
            .any(|limit| limit.contains("parse-error") || limit.starts_with("css-syntax:"))
        {
            return true;
        }
        let places = (rule.declarations.iter()).filter(|d| places_boxes(&d.css_property));
        let mut any = false;
        for declaration in places {
            any = true;
            let text = declaration.from.text.to_ascii_lowercase();
            // The size of a query container changes without a name.
            if text.contains("cq") || (text.contains("attr(") && !self.attributes.is_empty()) {
                return true;
            }
        }
        any && (!rule.containers.is_empty()
            || rule.match_limits.iter().any(unread)
            || self.touches(&rule.selector_ast))
    }

    fn touches(&self, selector: &sm::CssSelectorAst) -> bool {
        let sibling = |combinator: &sm::CssCombinator| {
            matches!(
                combinator,
                sm::CssCombinator::AdjacentSibling | sm::CssCombinator::GeneralSibling
            )
        };
        selector.parse_error
            || self.structure
                && (selector.combinators.iter().any(sibling)
                    || selector.relative_combinator.as_ref().is_some_and(sibling))
            || selector.compounds.iter().any(|compound| {
                (compound.classes.iter()).any(|class| self.classes.contains(class))
                    || (compound.attributes.iter()).any(|attribute| {
                        let name = attribute.name.to_ascii_lowercase();
                        self.attributes.contains(&name)
                            || name == "class" && !self.classes.is_empty()
                            || name == "style" && !self.styles.is_empty()
                    })
                    || compound.pseudo_classes.iter().any(|p| self.switches(p))
            })
    }

    fn switches(&self, pseudo: &sm::CssPseudoClass) -> bool {
        if pseudo.element {
            return pseudo.selectors.iter().any(|inner| self.touches(inner));
        }
        let changed = match pseudo.name.to_ascii_lowercase().as_str() {
            "root" | "host" | "scope" => false,
            // Pseudo-elements that also have the notation of CSS 2.
            "before" | "after" | "first-line" | "first-letter" => false,
            // The log ends with the first input of a pointer.
            "hover" | "active" => false,
            // `dir` and `href` are not plain attributes. `dir=auto` reads the text.
            "link" | "any-link" => false,
            "dir" | "empty" | "first-child" | "last-child" | "only-child" | "first-of-type"
            | "last-of-type" | "only-of-type" | "nth-child" | "nth-last-child" | "nth-of-type"
            | "nth-last-of-type" => self.structure,
            "focus" | "focus-visible" | "focus-within" => self.focus,
            "checked" | "disabled" | "enabled" | "open" | "popover-open" => {
                self.controls || self.structure
            }
            // Only what is inside decides, when it was read.
            "is" | "where" | "not" => pseudo.selectors.is_empty(),
            _ => true,
        };
        changed || pseudo.selectors.iter().any(|inner| self.touches(inner))
    }
}

/// Whether a declaration gives a value that places a box and that a transition could change.
fn places_boxes(property: &str) -> bool {
    if is_animation_property(property) || unprefixed(property).starts_with("transition") {
        return false;
    }
    // An unknown property, `all` and a custom property count as layout.
    let effect = dui_css::property_effects::classify(property);
    effect.affects_layout || effect.transform_family || effect.contains_positioned
}

/// Attributes without a style of their own in HTML and without a state that a pseudo-class
/// reads.
fn plain_attribute(name: &str) -> bool {
    name.starts_with("aria-")
        || name.starts_with("data-")
        || matches!(name, "no-intersect" | "role" | "title")
}

/// Whether the text of a `style` attribute declares nothing that places a box.
fn places_nothing(text: &str) -> bool {
    if text.trim().is_empty() {
        return true;
    }
    if text.contains(['{', '}', '@', '\\']) {
        return false;
    }
    let Ok(sheet) = dui_css::StylesheetFile::parse("inline.css", format!("a{{{text}}}")) else {
        return false;
    };
    let table = dui_css::cascade::parse_file(&sheet).model;
    !table.rules.is_empty()
        && table.rules.iter().all(|rule| {
            rule.selector == "a"
                && rule.match_limits.is_empty()
                && (rule.declarations.iter()).all(|d| !places_boxes(&d.css_property))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quiet(css: &str, log: &str) -> bool {
        let sheet = dui_css::StylesheetFile::parse("test.css", css.to_owned()).expect("css");
        DocumentChanges::parse(log)
            .is_some_and(|c| c.start_no_transition(&dui_css::cascade::parse_file(&sheet).model))
    }

    const PAGE: &str = "@keyframes enter{from{transform:translateY(12px)}to{transform:none}}
        .card{transform:translateY(12px);animation:enter 1s both paused;transition:all .3s}
        .card.in{animation-play-state:running;opacity:1;color:red}
        .card:hover{transform:translateY(-8px)}";

    #[test]
    fn paint_animation_and_transition_changes_start_no_moving_transition() {
        for log in [
            "0",
            "0\0.in",
            "0\0@data-animated\0@no-intersect",
            "0\0=animation-delay: 60ms; transition-delay: 60ms;\0=",
            "7\0.other\0@aria-hidden",
        ] {
            assert!(quiet(PAGE, log), "{log:?}");
        }
    }

    #[test]
    fn a_change_that_a_placing_style_can_depend_on_proves_nothing() {
        for (css, log) in [
            // The own transform, and a value that it reads from elsewhere.
            ("", "0\0.card"),
            (".wide{--x:4px}", "0\0.wide"),
            (".big{font-size:20px}", "0\0.big"),
            // Another property, on any element.
            (".in{margin-top:4px}", "0\0.in"),
            (".in .card{top:4px}", "0\0.in"),
            (":not(.in)>p{height:4px}", "0\0.in"),
            ("[data-on]~.card{height:4px}", "0\0@data-on"),
            ("[class*=x]{height:4px}", "0\0.box"),
            (".card{width:attr(data-w px)}", "0\0@data-on"),
            // States without a name.
            ("p:focus-within{height:4px}", "1"),
            ("p:checked{height:4px}", "2"),
            ("p:first-child{height:4px}", "4"),
            ("p+.card{height:4px}", "4"),
            ("p:has(.in){height:4px}", "0"),
            ("p:target{height:4px}", "0"),
            ("@container (width>1px){p{height:4px}}", "0"),
            (".card{height:4cqw}", "0"),
            ("@starting-style{.card{height:4px}}", "0"),
            // Sheets, attributes with a style of their own, and inline styles.
            ("", "8"),
            ("", "0\0@width"),
            ("", "0\0@id"),
            ("", "0\0=transform: none;"),
            ("", "0\0=--x: 4px;"),
            ("", "0\0=color: red; margin-top: 4px;"),
            ("", "0\0=color: red} p{top:0"),
            // Another form of the log.
            ("", ""),
            ("", "0\0in"),
        ] {
            assert!(!quiet(&format!("{PAGE}{css}"), log), "{css} {log:?}");
        }
        for (css, log) in [
            ("p:focus-within{color:red}", "1"),
            ("p:checked{color:red}", "2"),
            ("p:first-child{color:red}", "4"),
            ("p:first-child{height:4px}", "3"),
            ("p:has(.in){color:red}", "0"),
            ("p:before,p::after{height:4px}", "7\0.in"),
        ] {
            assert!(quiet(&format!("{PAGE}{css}"), log), "{css} {log:?}");
        }
    }
}
