//! The table of value kinds that the areas bring. The foundation owns it and names no area: the
//! crate root lists the areas (`areas.rs`) and builds the register from that list.

use super::fact::{FactUnit, FactValue, NativeFact};
use super::reason::Reason;
use super::rules::Rule;
use dui_core::source_model as sm;
use std::collections::BTreeMap;

/// What one area brings.
pub struct Area {
    pub controls: &'static [ControlKind],
    /// "foundation", "drawing", "flutter", …; unique.
    pub name: &'static str,
    /// Kinds of `kind` in the rules of rules/input/*.json: one fact's value converted.
    pub kinds: &'static [ValueKind],
    /// Kinds of the rules with `part`: the facts of one element combined into one value.
    pub groups: &'static [GroupKind],
}

/// A class is identified by its toolkit and its name. Two toolkits may share a name.
pub struct ControlKind {
    pub platform: &'static str,
    pub class: &'static str,
    pub read: fn(&[NativeFact]) -> Result<sm::Control, Reason>,
}

pub struct ValueKind {
    pub name: &'static str,
    /// The fact's value, absent when it has none (`null` is a value).
    pub convert: fn(Option<&FactValue>, &KindContext<'_>) -> Converted,
}

pub struct GroupKind {
    pub name: &'static str,
    pub combine: fn(&[GroupEntry<'_>], &KindContext<'_>) -> Option<Vec<Write>>,
    /// The reason for every part when `combine` gives nothing.
    pub unresolved: &'static str,
}

/// One fact of a group, with the rule that names its part.
pub struct GroupEntry<'a> {
    pub fact: &'a NativeFact,
    pub rule: &'a Rule,
}

pub enum Converted {
    /// The value of the rule's own property.
    Value(sm::StyleValue),
    /// Values of other properties than the rule names.
    Writes(Vec<Write>),
    /// The kind writes nothing for this value, and that is no gap.
    Nothing,
    Unconverted(Reason),
}

pub struct Write {
    pub property: sm::StyleProperty,
    pub value: sm::StyleValue,
}

/// What a kind may read besides the value: only what the caller gave.
pub struct KindContext<'a> {
    /// The fact's platform as it wrote it. The foundation never tells platforms apart.
    pub platform: &'a str,
    pub unit: &'a FactUnit,
    pub rule: &'a Rule,
}

/// A kind of a rule that no area brings yet, and the area that will.
pub struct NotPorted {
    pub kind: &'static str,
    pub area: &'static str,
}

#[derive(Debug, PartialEq)]
pub enum RegisterError {
    DuplicateArea(&'static str),
    DuplicateControl(&'static str, &'static str),
    /// Two areas, or one area twice, bring a kind of this name.
    Duplicate(&'static str),
    /// A kind is registered and also listed as not ported.
    PortedAndNot(&'static str),
    /// A rule of the tables names a kind that no area brings and the list of kinds not ported
    /// yet does not name.
    Unknown(String),
}

/// What a kind name stands for.
pub enum Registered<'a> {
    Value(&'a ValueKind),
    Group(&'a GroupKind),
    NotPorted(&'a NotPorted),
}

/// Built once from the list of areas; it does not change afterwards.
pub struct Register {
    controls: BTreeMap<(&'static str, &'static str), &'static ControlKind>,
    kinds: BTreeMap<&'static str, Registered<'static>>,
}

impl Register {
    pub fn new(
        areas: &[&'static Area],
        not_ported: &'static [NotPorted],
    ) -> Result<Register, RegisterError> {
        let mut kinds = BTreeMap::new();
        let mut controls = BTreeMap::new();
        let mut names = std::collections::BTreeSet::new();
        for area in areas {
            if !names.insert(area.name) {
                return Err(RegisterError::DuplicateArea(area.name));
            }
            for control in area.controls {
                let key = (control.platform, control.class);
                if controls.insert(key, control).is_some() {
                    return Err(RegisterError::DuplicateControl(key.0, key.1));
                }
            }
            let values = area
                .kinds
                .iter()
                .map(|kind| (kind.name, Registered::Value(kind)));
            let groups = area
                .groups
                .iter()
                .map(|group| (group.name, Registered::Group(group)));
            for (name, entry) in values.chain(groups) {
                if kinds.insert(name, entry).is_some() {
                    return Err(RegisterError::Duplicate(name));
                }
            }
        }
        for entry in not_ported {
            if kinds.contains_key(entry.kind) {
                return Err(RegisterError::PortedAndNot(entry.kind));
            }
            kinds.insert(entry.kind, Registered::NotPorted(entry));
        }
        Ok(Register { kinds, controls })
    }

    pub fn control(&self, platform: &str, class: &str) -> Option<&ControlKind> {
        self.controls.get(&(platform, class)).copied()
    }

    /// Every kind that the tables name is known.
    pub fn check<'a>(&self, kinds: impl Iterator<Item = &'a str>) -> Result<(), RegisterError> {
        for kind in kinds {
            if !self.kinds.contains_key(kind) {
                return Err(RegisterError::Unknown(kind.to_owned()));
            }
        }
        Ok(())
    }

    pub fn kind(&self, name: &str) -> Option<&Registered<'static>> {
        self.kinds.get(name)
    }

    /// The names of every kind the register knows, ported or not.
    pub fn names(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.kinds.keys().copied()
    }
}
