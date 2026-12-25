//! The rules of a table by the names that their declarations write.
//!
//! Which properties a declaration can decide follows from its names alone. A sheet has thousands
//! of declarations and few different sets of names, so each set is asked once for a property.

use super::cache::DECLARATION_SHAPES_CACHE;
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

struct Shape {
    /// The rule and the place in it of one declaration with these names.
    example: (usize, usize),
    rules: Vec<usize>,
}

pub(super) struct DeclarationShapes(Vec<Shape>);

impl DeclarationShapes {
    pub(super) fn of(table: &sm::BuiltCssCascade, table_id: usize) -> Rc<Self> {
        DECLARATION_SHAPES_CACHE.with(|cache| {
            let mut cache = cache.borrow_mut();
            let shapes = cache
                .entry(table_id)
                .or_insert_with(|| Rc::new(Self::collect(table)));
            shapes.clone()
        })
    }

    fn collect(table: &sm::BuiltCssCascade) -> Self {
        fn names(longhands: &[sm::BuiltCssLonghand]) -> Vec<&str> {
            let names = longhands.iter().map(|longhand| &longhand.css_property);
            names.map(String::as_str).collect()
        }
        let mut shapes: BTreeMap<_, Shape> = BTreeMap::new();
        for (index, rule) in table.rules.iter().enumerate() {
            for (place, declaration) in rule.declarations.iter().enumerate() {
                let key = (
                    declaration.css_property.as_str(),
                    names(&declaration.longhands),
                    names(&declaration.omitted_longhand_resets),
                );
                let shape = shapes.entry(key).or_insert_with(|| Shape {
                    example: (index, place),
                    rules: Vec::new(),
                });
                if shape.rules.last() != Some(&index) {
                    shape.rules.push(index);
                }
            }
        }
        Self(shapes.into_values().collect())
    }

    /// The rules with a declaration that `writes` accepts by its names, in table order.
    pub(super) fn rules(
        &self,
        table: &sm::BuiltCssCascade,
        writes: impl Fn(&sm::BuiltCssDeclaration) -> bool,
    ) -> BTreeSet<usize> {
        let accepted = self.0.iter().filter(|shape| {
            let (rule, place) = shape.example;
            writes(&table.rules[rule].declarations[place])
        });
        accepted.flat_map(|shape| &shape.rules).copied().collect()
    }
}
