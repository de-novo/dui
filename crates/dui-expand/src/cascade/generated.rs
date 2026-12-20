//! Literal generated text belongs to the originating box. Never insert a DOM
//! child: that would change :empty, sibling paths and the source text inventory.
use super::{
    ClassEvidence, ElementTree, Rank, Tri, Viewport, contribution, rank, rule_state_uncached, sm,
    subject_mismatch,
};
use dui_css::syntax::ContentQuoteUse as QuoteUse;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

/// Index by a required class in the subject. Icon fonts frequently ship
/// thousands of rules even when a page uses just a handful of glyphs.
#[derive(Default)]
struct Index<'a> {
    common: Vec<Candidate>,
    classes: BTreeMap<&'a str, Vec<Candidate>>,
}

// A broad selector may match every host. Prepare its owner at most once,
// and avoid copying rules for unused icon classes.
struct Candidate {
    rule_index: usize,
    owner: OnceCell<Option<Box<sm::BuiltCssRule>>>,
}

fn owner_rule(rule: &sm::BuiltCssRule) -> Option<Box<sm::BuiltCssRule>> {
    pseudo_owner_rule(rule).map(|(_, owner)| owner)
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

fn side(name: &str) -> Option<usize> {
    match name {
        "before" => Some(0),
        "after" => Some(1),
        _ => None,
    }
}

struct Query<'a> {
    table: &'a sm::BuiltCssCascade,
    tree: &'a ElementTree,
    viewport: Option<Viewport>,
    scheme: Option<sm::ColorScheme>,
    index: [Index<'a>; 2],
    properties: BTreeSet<String>,
}

impl Query<'_> {
    fn resolve(&self, element: usize, index: &Index<'_>) -> Option<sm::GeneratedString> {
        let record = self.tree.element(element);
        let classes = match &record.classes {
            ClassEvidence::Closed(classes) => classes,
            ClassEvidence::Finite { yes, maybe } if maybe.is_empty() => yes,
            ClassEvidence::Finite { .. } | ClassEvidence::PartiallyKnown(_) => return None,
        };
        let rules = index.common.iter().chain(
            classes
                .iter()
                .filter_map(|name| index.classes.get(name.as_str()))
                .flatten(),
        );
        let mut winner: Option<(Rank, &sm::StyleValue, &sm::Location)> = None;
        for candidate in rules {
            let i = candidate.rule_index;
            let rule = &self.table.rules[i];
            if subject_mismatch(&rule.selector_ast, self.tree, element, 0) {
                continue;
            }
            // Test the originating element, but rank the original selector.
            // Keep these selector-cache identities separate from host rules.
            let owner = candidate.owner.get_or_init(|| owner_rule(rule)).as_ref()?;
            let state = rule_state_uncached(
                owner,
                self.table.rules.len() + i,
                self.table,
                self.tree,
                element,
                self.viewport,
                self.scheme,
            )
            .0;
            if state == Tri::No {
                continue;
            }
            // With a separate box or font, inherited inline text alone would
            // be misleading. Box sizing has no effect on an auto inline box.
            if state != Tri::Yes
                || rule
                    .declarations
                    .iter()
                    .any(|d| !matches!(d.css_property.as_str(), "content" | "box-sizing"))
            {
                return None;
            }
            if !rule
                .declarations
                .iter()
                .any(|d| d.css_property == "content")
            {
                continue;
            }
            let candidate = contribution(rule, &self.properties, None)?;
            let priority = rank(self.table, rule, &candidate);
            let value = &rule.declarations[candidate.declaration_index]
                .longhands
                .iter()
                .find(|l| l.css_property == "content")?
                .value;
            if winner.as_ref().is_none_or(|(best, _, _)| priority > *best) {
                winner = Some((priority, value, &candidate.from.location));
            }
        }
        let (_, sm::StyleValue::Unresolved { text, .. }, location) = winner? else {
            return None;
        };
        Some(sm::GeneratedString {
            text: dui_css::syntax::literal_content(text)?,
            location: location.clone(),
        })
    }

    fn visit(&self, node: &mut sm::Node) {
        if let sm::Node::Element(host) = node
            && let Some(&idx) = self.tree.by_id.get(&host.id)
        {
            let record = self.tree.element(idx);
            if !record.svg_namespace
                && !record.opaque_component
                && matches!(
                    record.tag.as_str(),
                    "i" | "span"
                        | "b"
                        | "em"
                        | "a"
                        | "strong"
                        | "small"
                        | "div"
                        | "p"
                        | "label"
                        | "button"
                        | "li"
                )
            {
                let before = self.resolve(idx, &self.index[0]);
                let after = self.resolve(idx, &self.index[1]);
                if before.is_some() || after.is_some() {
                    host.generated_text = Some(Box::new(sm::GeneratedText { before, after }));
                }
            }
        }
        for child in node.children_mut() {
            self.visit(child);
        }
    }
}

fn quote_content_use(value: &sm::StyleValue) -> QuoteUse {
    match value {
        sm::StyleValue::Keyword { value } => dui_css::syntax::content_quote_use(value),
        sm::StyleValue::Unresolved { text, .. } => dui_css::syntax::content_quote_use(text),
        sm::StyleValue::Token { resolved, .. } => resolved
            .as_deref()
            .map_or(QuoteUse::Unknown, quote_content_use),
        _ => QuoteUse::Unknown,
    }
}

struct QuoteCandidate {
    rule_index: usize,
    owner: OnceCell<Option<(usize, Box<sm::BuiltCssRule>)>>,
}

#[derive(Default)]
struct QuoteIndex<'a> {
    common: Vec<QuoteCandidate>,
    classes: BTreeMap<&'a str, Vec<QuoteCandidate>>,
}

struct QuoteScan<'a> {
    table: &'a sm::BuiltCssCascade,
    tree: &'a ElementTree,
    viewport: Option<Viewport>,
    scheme: Option<sm::ColorScheme>,
    index: QuoteIndex<'a>,
    properties: BTreeSet<String>,
    any_supported_quote_candidate: bool,
    global_unknown: bool,
}

impl QuoteScan<'_> {
    fn possible(&self, element: usize) -> bool {
        if self.global_unknown {
            return true;
        }
        let record = self.tree.element(element);
        let classes = match &record.classes {
            ClassEvidence::Closed(classes) => Some(classes),
            ClassEvidence::Finite { yes, maybe } if maybe.is_empty() => Some(yes),
            ClassEvidence::Finite { .. } | ClassEvidence::PartiallyKnown(_) => None,
        };
        let Some(classes) = classes else {
            // The class index is only a performance structure. When class membership
            // is open we cannot enumerate the missing classes, so a quote-capable
            // pseudo rule anywhere remains possible on this host.
            return self.any_supported_quote_candidate;
        };
        let rules = self.index.common.iter().chain(
            classes
                .iter()
                .filter_map(|name| self.index.classes.get(name.as_str()))
                .flatten(),
        );
        let mut yes: [Vec<(Rank, QuoteUse)>; 3] = [Vec::new(), Vec::new(), Vec::new()];
        for candidate in rules {
            let i = candidate.rule_index;
            let rule = &self.table.rules[i];
            if subject_mismatch(&rule.selector_ast, self.tree, element, 0) {
                continue;
            }
            let Some(contribution) = contribution(rule, &self.properties, None) else {
                continue;
            };
            let use_ = quote_content_use(&contribution.value);
            let Some((slot, owner)) = candidate.owner.get().and_then(Option::as_ref) else {
                if use_.creates_quote() {
                    return true;
                }
                continue;
            };
            let state = rule_state_uncached(
                owner,
                self.table.rules.len() + i,
                self.table,
                self.tree,
                element,
                self.viewport,
                self.scheme,
            )
            .0;
            match state {
                Tri::No => {}
                Tri::Maybe => {
                    if use_.creates_quote() {
                        return true;
                    }
                }
                Tri::Yes => {
                    yes[*slot].push((rank(self.table, rule, &contribution), use_));
                }
            }
        }
        // HTML Standard 15.3.4 expects q::before/after to generate open/close
        // quotes in the UA origin. Those rules are not part of the embedded UA
        // cascade because `content` is otherwise unmodeled; represent them here
        // as the lowest-origin fallback, not as positive generated text.
        let html_q = !record.svg_namespace && record.tag == "q";
        yes.into_iter().enumerate().any(|(slot, candidates)| {
            if candidates.is_empty() {
                return html_q && slot < 2;
            }
            let Some(best) = candidates.iter().map(|(priority, _)| *priority).max() else {
                return false;
            };
            candidates
                .iter()
                .filter(|(priority, _)| *priority == best)
                .any(|(_, use_)| use_.creates_quote())
        })
    }

    fn visit(&self, node: &sm::Node, out: &mut BTreeSet<String>) {
        if let sm::Node::Element(host) = node
            && let Some(&idx) = self.tree.by_id.get(&host.id)
        {
            let record = self.tree.element(idx);
            if !record.svg_namespace && self.possible(idx) {
                out.insert(host.id.clone());
            }
        }
        for child in node.children() {
            self.visit(child, out);
        }
    }
}

/// Elements whose before/after/marker generated content can contain a quote
/// keyword, plus whether the negative proof itself is unavailable. A content
/// value that is only uncertain counts as possible: the layout proof may use
/// the set only as an absence proof, never as positive generated text.
fn quote_content_evidence(
    root: &sm::Node,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    viewport: Option<Viewport>,
    scheme: Option<sm::ColorScheme>,
) -> (BTreeSet<String>, bool) {
    let properties = BTreeSet::from(["content".into()]);
    let mut index = QuoteIndex::default();
    let mut any_supported_quote_candidate = false;
    // CSS Content 3 gives `content` discrete animation type. Keyframe values are
    // not represented in the built cascade, so any possibly animated `content`
    // (or an incomplete keyframe property census) closes the negative proof.
    let mut global_unknown = table.keyframes.iter().any(|frame| {
        frame.properties_unknown
            || frame
                .properties
                .iter()
                .any(|property| property == "content")
    });
    for (i, rule) in table.rules.iter().enumerate() {
        let Some(contribution) = contribution(rule, &properties, None) else {
            continue;
        };
        let use_ = quote_content_use(&contribution.value);
        let owner = pseudo_owner_rule(rule);
        if owner.is_some() {
            any_supported_quote_candidate |= use_.creates_quote();
            let cell = OnceCell::new();
            let _ = cell.set(owner);
            let candidate = QuoteCandidate {
                rule_index: i,
                owner: cell,
            };
            if let Some(name) = rule
                .selector_ast
                .compounds
                .last()
                .and_then(|subject| subject.classes.first())
            {
                index.classes.entry(name).or_default().push(candidate);
            } else {
                index.common.push(candidate);
            }
        } else if use_.creates_quote() && dui_css::rule_targets_pseudo_element(rule) {
            // A pseudo-element whose originating selector cannot be stripped is
            // not assignable to one host here. Keep every negative proof closed.
            global_unknown = true;
        }
    }
    let scan = QuoteScan {
        table,
        tree,
        viewport,
        scheme,
        index,
        properties,
        any_supported_quote_candidate,
        global_unknown,
    };
    let mut elements = BTreeSet::new();
    scan.visit(root, &mut elements);
    (elements, global_unknown)
}

pub(super) fn apply(
    root: &mut sm::Node,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    viewport: Option<Viewport>,
    scheme: Option<sm::ColorScheme>,
) -> (BTreeSet<String>, bool) {
    let quote_evidence = quote_content_evidence(root, table, tree, viewport, scheme);
    let mut index = [Index::default(), Index::default()];
    let mut has_content = false;
    for (i, rule) in table.rules.iter().enumerate() {
        let Some(subject) = rule.selector_ast.compounds.last() else {
            continue;
        };
        for pseudo in &subject.pseudo_classes {
            let Some(slot) = side(&pseudo.name) else {
                continue;
            };
            if rule
                .declarations
                .iter()
                .all(|d| d.css_property == "box-sizing")
            {
                continue;
            }
            has_content |= rule
                .declarations
                .iter()
                .any(|d| d.css_property == "content");
            let candidate = Candidate {
                rule_index: i,
                owner: OnceCell::new(),
            };
            if let Some(name) = subject.classes.first() {
                index[slot].classes.entry(name).or_default().push(candidate);
            } else {
                index[slot].common.push(candidate);
            }
        }
    }
    if has_content {
        Query {
            table,
            tree,
            viewport,
            scheme,
            index,
            properties: BTreeSet::from(["content".into()]),
        }
        .visit(root);
    }
    quote_evidence
}
