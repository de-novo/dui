//! Finds rules and candidate rule lists by identifier and by property.

use super::cache::{
    CANDIDATE_RULE_INDEX_CACHE, RULE_IDS_CACHE, RULE_INDEX_CACHE, RuleQuestion,
    uniform_shorthand_parts,
};
use super::contribution::{declared_value, shorthand_covers};
use super::declaration_shapes::DeclarationShapes;
use super::evidence::{CandidateRuleIds, CandidateRuleIndices};
use super::identity::intern_candidate_rule_ids;
use super::logical_competitors::logical_competitors;
use super::property_names::style_css_property;
use dui_core::source_model as sm;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

pub(super) fn rule_index_by_id(
    table: &sm::BuiltCssCascade,
    table_id: usize,
    rule_id: &str,
) -> Option<usize> {
    RULE_INDEX_CACHE.with(|cache| {
        cache
            .borrow_mut()
            .entry(table_id)
            .or_insert_with(|| {
                table
                    .rules
                    .iter()
                    .enumerate()
                    .map(|(index, rule)| (rule.id.clone(), index))
                    .collect()
            })
            .get(rule_id)
            .copied()
    })
}

pub(super) fn rule_by_id<'a>(
    table: &'a sm::BuiltCssCascade,
    table_id: usize,
    rule_id: &str,
) -> Option<&'a sm::BuiltCssRule> {
    rule_index_by_id(table, table_id, rule_id).and_then(|index| table.rules.get(index))
}

pub(super) fn cached_candidate_rule_indices(
    table: &sm::BuiltCssCascade,
    table_id: usize,
    candidate_rule_ids: &[String],
    cache_key: usize,
) -> Rc<CandidateRuleIndices> {
    let key = (table_id, cache_key);
    if let Some(cached) = CANDIDATE_RULE_INDEX_CACHE.with(|cache| cache.borrow().get(&key).cloned())
    {
        return cached;
    }
    let indices = Rc::new(CandidateRuleIndices::new(
        candidate_rule_ids
            .iter()
            .map(|rule_id| rule_index_by_id(table, table_id, rule_id))
            .collect(),
    ));
    CANDIDATE_RULE_INDEX_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, indices.clone());
    });
    indices
}

pub(super) enum CandidateRuleIdIter<'a> {
    Direct(std::slice::Iter<'a, String>),
    Merged(std::vec::IntoIter<&'a str>),
}

impl<'a> Iterator for CandidateRuleIdIter<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Self::Direct(iter) => iter.next().map(String::as_str),
            Self::Merged(iter) => iter.next(),
        }
    }
}

pub(super) fn exact_rule_ids_uncached(
    table: &sm::BuiltCssCascade,
    table_id: usize,
    css_property: &str,
) -> BTreeSet<String> {
    let writes = |declaration: &sm::BuiltCssDeclaration| {
        declaration
            .longhands
            .iter()
            .chain(declaration.omitted_longhand_resets.iter())
            .any(|longhand| longhand.css_property == css_property)
            || shorthand_covers(&declaration.css_property, css_property)
    };
    DeclarationShapes::of(table, table_id)
        .rules(table, writes)
        .into_iter()
        .map(|index| table.rules[index].id.clone())
        .collect()
}

pub(super) fn exact_rule_ids(
    table: &sm::BuiltCssCascade,
    table_id: usize,
    css_property: &str,
) -> Rc<CandidateRuleIds> {
    kept_rule_ids(RuleQuestion::Exact, table_id, css_property, || {
        let ids = exact_rule_ids_uncached(table, table_id, css_property);
        intern_candidate_rule_ids(table_id, ids.into_iter().collect())
    })
}

/// The answer to `question` about `css_property`, found once for each table.
pub(super) fn kept_rule_ids(
    question: RuleQuestion,
    table_id: usize,
    css_property: &str,
    find: impl FnOnce() -> Rc<CandidateRuleIds>,
) -> Rc<CandidateRuleIds> {
    let key = (table_id, question);
    let known = RULE_IDS_CACHE.with_borrow(|cache| cache.get(&key)?.get(css_property).cloned());
    known.unwrap_or_else(|| {
        let ids = find();
        RULE_IDS_CACHE.with_borrow_mut(|cache| {
            let lists = cache.entry(key).or_default();
            lists.insert(css_property.to_owned(), ids.clone());
        });
        ids
    })
}

pub(super) fn singleton(css_property: &str) -> BTreeSet<String> {
    BTreeSet::from([css_property.to_owned()])
}

thread_local! {
    static SINGLETON_PROPERTIES_CACHE: RefCell<BTreeMap<String, Rc<BTreeSet<String>>>> =
        const { RefCell::new(BTreeMap::new()) };
}

pub(super) fn singleton_cached(css_property: &str) -> Rc<BTreeSet<String>> {
    if let Some(cached) =
        SINGLETON_PROPERTIES_CACHE.with(|cache| cache.borrow().get(css_property).cloned())
    {
        return cached;
    }
    let value = Rc::new(singleton(css_property));
    SINGLETON_PROPERTIES_CACHE.with(|cache| {
        cache
            .borrow_mut()
            .insert(css_property.to_owned(), value.clone());
    });
    value
}

fn inferred_candidate_rule_ids_uncached(
    table: &sm::BuiltCssCascade,
    table_id: usize,
    css_property: &str,
) -> Rc<CandidateRuleIds> {
    let mut properties = singleton(css_property);
    if let Some(competitors) = logical_competitors(css_property) {
        properties.extend(competitors.iter().cloned());
    }
    if let Some(parts) = uniform_shorthand_parts(css_property) {
        properties.extend(parts.iter().cloned());
        for part in parts.iter() {
            if let Some(competitors) = logical_competitors(part) {
                properties.extend(competitors.iter().cloned());
            }
        }
    }
    let writes = |declaration: &sm::BuiltCssDeclaration| {
        declared_value(declaration, &properties, Some(css_property)).is_some()
    };
    let ids = DeclarationShapes::of(table, table_id)
        .rules(table, writes)
        .into_iter()
        .map(|index| &table.rules[index])
        .filter(|rule| !dui_css::rule_targets_pseudo_element(rule))
        .map(|rule| rule.id.clone())
        .collect::<BTreeSet<_>>();
    let ids = ids.into_iter().collect();
    intern_candidate_rule_ids(table_id, ids)
}

pub(super) fn inferred_candidate_rule_ids(
    table: &sm::BuiltCssCascade,
    table_id: usize,
    css_property: &str,
) -> Rc<CandidateRuleIds> {
    kept_rule_ids(RuleQuestion::Inferred, table_id, css_property, || {
        inferred_candidate_rule_ids_uncached(table, table_id, css_property)
    })
}

pub(super) fn inferred_reference(
    property: sm::StyleProperty,
) -> Option<(sm::BuiltCssCascadeReference, String)> {
    let css_property = style_css_property(property)?.to_owned();
    Some((
        sm::BuiltCssCascadeReference {
            candidate_set_id: "expanded-element-candidates".into(),
            css_property: css_property.clone(),
            proof: sm::BuiltCssCascadeProof::DefinitionLocalIncomplete,
            incompleteness: Vec::new(),
        },
        css_property,
    ))
}
