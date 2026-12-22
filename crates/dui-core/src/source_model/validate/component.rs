//! Checks one component.

use super::check::Check;
use super::scope::Scope;
use crate::source_model::component::Component;
use std::collections::{BTreeMap, BTreeSet};

impl<'a> Check<'a> {
    pub(super) fn component(&mut self, pointer: &str, component: &'a Component) {
        self.non_empty(format!("{pointer}/id"), &component.id);
        self.non_empty(format!("{pointer}/name"), &component.name);
        self.location(&format!("{pointer}/location"), &component.location);
        let mut scope = Scope {
            component,
            slots: BTreeMap::new(),
            lists: Vec::new(),
            bindings: BTreeSet::new(),
        };
        let mut names = BTreeSet::new();
        for (index, slot) in component.slots.iter().enumerate() {
            let slot_pointer = format!("{pointer}/slots/{index}");
            self.non_empty(format!("{slot_pointer}/id"), &slot.id);
            self.non_empty(format!("{slot_pointer}/name"), &slot.name);
            if !self.slot_ids.insert(slot.id.as_str()) {
                self.error(
                    format!("{slot_pointer}/id"),
                    format!("duplicate identifier {:?}", slot.id),
                );
            }
            if !names.insert(slot.name.as_str()) {
                self.error(
                    format!("{slot_pointer}/name"),
                    format!("duplicate slot name {:?}", slot.name),
                );
            }
            self.type_ref(&format!("{slot_pointer}/type"), &slot.ty);
            self.location(&format!("{slot_pointer}/location"), &slot.location);
            scope.slots.insert(slot.id.as_str(), slot);
        }
        for (index, slot) in component.slots.iter().enumerate() {
            if let Some(initial) = &slot.initial {
                self.expr(&format!("{pointer}/slots/{index}/initial"), initial, &scope);
            }
            if let Some(first_visit) = &slot.first_visit {
                self.expr(
                    &format!("{pointer}/slots/{index}/firstVisit"),
                    first_visit,
                    &scope,
                );
            }
            if let Some(measurement) = &slot.measurement {
                let measurement_pointer = format!("{pointer}/slots/{index}/measurement");
                let mut dependencies = BTreeSet::new();
                for dependency in &measurement.depends_on {
                    if !scope.slots.contains_key(dependency.as_str()) {
                        self.error(
                            format!("{measurement_pointer}/dependsOn"),
                            format!("missing measured dependency slot {dependency:?}"),
                        );
                    }
                    if !dependencies.insert(dependency.as_str()) {
                        self.error(
                            format!("{measurement_pointer}/dependsOn"),
                            format!("duplicate measured dependency slot {dependency:?}"),
                        );
                    }
                }
                if let Some(first_render) = &measurement.first_render {
                    self.expr(
                        &format!("{measurement_pointer}/firstRender"),
                        first_render,
                        &scope,
                    );
                }
            }
        }
        self.node(&format!("{pointer}/root"), &component.root, &scope);
    }
}
