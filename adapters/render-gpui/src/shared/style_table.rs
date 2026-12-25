//! The computed styles of a page by node id. Most elements of a page look like another one, and
//! a text has the values of the element around it, so equal styles are kept once, also those of
//! different cards.

use super::{alike::Alike, style_values::Values};
use crate::{LengthValue, RValue};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
};

thread_local! {
    /// The different styles of all cards, by [`key`].
    static KNOWN: RefCell<Alike<Values>> = RefCell::default();
}

/// The copy of `values` that all nodes with these values share.
pub(super) fn share(values: Values) -> Arc<Values> {
    KNOWN.with_borrow_mut(|known| known.share(key(&values), values))
}

#[derive(Clone, Default)]
pub(crate) struct StyleTable(BTreeMap<String, Arc<Values>>);

impl StyleTable {
    pub(crate) fn get(&self, id: &str) -> Option<&Values> {
        self.0.get(id).map(Arc::as_ref)
    }

    /// The style of a node alone, to change it.
    pub(super) fn get_mut(&mut self, id: &str) -> Option<&mut Values> {
        self.0.get_mut(id).map(Arc::make_mut)
    }

    pub(super) fn values(&self) -> impl Iterator<Item = &Values> {
        self.0.values().map(Arc::as_ref)
    }

    pub(super) fn insert(&mut self, id: String, values: Arc<Values>) {
        self.0.insert(id, values);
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
        &self.0[id]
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
            let style = share(values("opacity", RValue::Number(0.5)));
            table.insert(id.into(), style);
        }
        assert!(Arc::ptr_eq(&table.0["a"], &table.0["b"]));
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
        let (a, b) = (share(layers("a.png")), share(layers("b.png")));
        assert_eq!((&*a, &*b), (&layers("a.png"), &layers("b.png")));
    }
}
