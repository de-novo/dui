//! The computed styles of a page by node id. Most elements of a page look like another one, and
//! a text has the values of the element around it, so equal styles are kept once.

use super::style_values::Values;
use crate::{LengthValue, RValue};
use std::{
    collections::BTreeMap,
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
};

#[derive(Clone, Default)]
pub(crate) struct StyleTable {
    styles: BTreeMap<String, Arc<Values>>,
    /// The different styles so far, by [`key`]. Empty when all are collected.
    known: BTreeMap<u64, Vec<Arc<Values>>>,
}

impl StyleTable {
    pub(crate) fn get(&self, id: &str) -> Option<&Values> {
        self.styles.get(id).map(Arc::as_ref)
    }

    /// The style of a node alone, to change it.
    pub(super) fn get_mut(&mut self, id: &str) -> Option<&mut Values> {
        self.styles.get_mut(id).map(Arc::make_mut)
    }

    pub(super) fn values(&self) -> impl Iterator<Item = &Values> {
        self.styles.values().map(Arc::as_ref)
    }

    /// The copy of `values` that all nodes with these values share.
    pub(super) fn share(&mut self, values: Values) -> Arc<Values> {
        let alike = self.known.entry(key(&values)).or_default();
        if let Some(known) = alike.iter().find(|known| ***known == values) {
            return known.clone();
        }
        let values = Arc::new(values);
        alike.push(values.clone());
        values
    }

    pub(super) fn insert(&mut self, id: String, values: Arc<Values>) {
        self.styles.insert(id, values);
    }

    /// Ends the collecting.
    pub(super) fn settle(&mut self) {
        self.known.clear();
    }
}

/// A number that equal styles share. Styles with the same number can still differ.
fn key(values: &Values) -> u64 {
    let mut hasher = DefaultHasher::new();
    for (name, value) in values {
        name.hash(&mut hasher);
        match value {
            RValue::Length(LengthValue::Px(length) | LengthValue::Fraction(length)) => {
                length.to_bits().hash(&mut hasher);
            }
            RValue::Number(number) => number.to_bits().hash(&mut hasher),
            RValue::Color(color) => color.hash(&mut hasher),
            RValue::Keyword(keyword) => keyword.hash(&mut hasher),
            RValue::Calculation(_)
            | RValue::Tracks(_)
            | RValue::Transforms(_)
            | RValue::FillLayers(_)
            | RValue::NineSlice(_)
            | RValue::TextShadows(_)
            | RValue::Position(_)
            | RValue::Image(_) => {}
        }
    }
    hasher.finish()
}

#[cfg(test)]
impl std::ops::Index<&str> for StyleTable {
    type Output = Values;

    fn index(&self, id: &str) -> &Values {
        &self.styles[id]
    }
}

#[cfg(test)]
impl FromIterator<(String, Values)> for StyleTable {
    fn from_iter<T: IntoIterator<Item = (String, Values)>>(styles: T) -> Self {
        let mut table = Self::default();
        for (id, values) in styles {
            table.insert(id, Arc::new(values));
        }
        table
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(name: &str, value: RValue) -> Values {
        Values::from([(name.to_owned(), value)])
    }

    #[test]
    fn equal_styles_are_kept_once_and_changed_alone() {
        let mut table = StyleTable::default();
        for id in ["a", "b"] {
            let style = table.share(values("opacity", RValue::Number(0.5)));
            table.insert(id.into(), style);
        }
        assert!(Arc::ptr_eq(&table.styles["a"], &table.styles["b"]));
        table.settle();
        table
            .get_mut("a")
            .expect("a style")
            .insert("opacity".into(), RValue::Number(1.0));
        assert_eq!(table["a"], values("opacity", RValue::Number(1.0)));
        assert_eq!(table["b"], values("opacity", RValue::Number(0.5)));
    }

    #[test]
    fn styles_with_the_same_key_but_other_values_stay_apart() {
        let layers = |url: &str| values("fillLayers", RValue::FillLayers(url.into()));
        assert_eq!(key(&layers("a.png")), key(&layers("b.png")));
        let mut table = StyleTable::default();
        let (a, b) = (table.share(layers("a.png")), table.share(layers("b.png")));
        assert_eq!((&*a, &*b), (&layers("a.png"), &layers("b.png")));
    }
}
