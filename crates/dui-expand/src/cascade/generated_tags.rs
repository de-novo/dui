//! The tags of generated boxes and the selectors that can match them.

use dui_core::source_model as sm;

pub(super) const TAGS: [&str; 6] = [
    sm::GENERATED_BEFORE_TAG,
    sm::GENERATED_AFTER_TAG,
    sm::GENERATED_FIRST_LETTER_TAG,
    sm::GENERATED_FIRST_LINE_TAG,
    super::selection_box::TAG,
    super::selection_box::PLACEHOLDER_TAG,
];

pub(super) const NAMES: [&str; 6] = [
    "before",
    "after",
    "first-letter",
    "first-line",
    "selection",
    "placeholder",
];

/// Whether the slot is a typographic box, which exists without `content`.
pub(super) fn typographic(slot: usize) -> bool {
    slot >= 2
}

pub(super) fn is_generated(tag: &str) -> bool {
    TAGS.contains(&tag)
}

/// Whether `compound` cannot match an element with `tag` because exactly one of them is
/// a generated box. Not even `*` matches a pseudo-element (Selectors 4 §3.6.4).
pub(super) fn compound_excluded(compound: &sm::CssSelectorCompound, tag: &str) -> bool {
    let wanted = compound.tag.as_deref().filter(|tag| is_generated(tag));
    (wanted.is_some() || is_generated(tag)) && wanted != Some(tag)
}

/// The generated-box tag this rule's subject requires.
pub(super) fn subject_tag(rule: &sm::BuiltCssRule) -> Option<&'static str> {
    let subject = rule.selector_ast.compounds.last()?.tag.as_deref()?;
    TAGS.into_iter().find(|tag| *tag == subject)
}

pub(super) fn typographic_tag(tag: &str) -> bool {
    TAGS.iter()
        .position(|known| *known == tag)
        .is_some_and(typographic)
}

/// Strip one trailing generated-content pseudo-element from the selector and
/// return its content slot together with the originating-element selector.
/// The cascade evaluator has no pseudo-element boxes: `before`, `after` and
/// `marker` all compete on their originating element here, while remaining
/// pseudo-elements or a parse error make the owner unproven.
pub(super) fn pseudo_owner_rule(rule: &sm::BuiltCssRule) -> Option<(usize, Box<sm::BuiltCssRule>)> {
    let mut owner = rule.clone();
    owner.declarations.clear();
    let subject = owner.selector_ast.compounds.last_mut()?;
    let pseudo = subject.pseudo_classes.pop()?;
    let slot = match pseudo.name.as_str() {
        "before" => 0,
        "after" => 1,
        "marker" => 2,
        _ => return None,
    };
    if pseudo.argument.is_some()
        || dui_css::rule_targets_pseudo_element(&owner)
        || owner.selector_ast.parse_error
    {
        return None;
    }
    Some((slot, Box::new(owner)))
}
