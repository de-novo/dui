//! Checks the built stylesheet cascade.

use super::check::Check;
use crate::source_model::built_css::cascade::{
    BuiltCssCascade, BuiltCssDeclaration, BuiltCssKeyframes, BuiltCssRegisteredProperty,
    BuiltCssRule,
};
use crate::source_model::built_css::condition::BuiltCssMediaCondition;
use crate::source_model::length::LengthUnit;
use std::collections::BTreeSet;

impl<'a> Check<'a> {
    /// The checks every built CSS declaration meets, in a rule or in a keyframe block.
    fn built_declaration(&mut self, pointer: &str, declaration: &BuiltCssDeclaration) {
        self.non_empty(format!("{pointer}/cssProperty"), &declaration.css_property);
        if declaration.longhands.is_empty() {
            self.error(format!("{pointer}/longhands"), "must not be empty");
        }
        for (kind, values) in [
            ("longhands", &declaration.longhands),
            (
                "omittedLonghandResets",
                &declaration.omitted_longhand_resets,
            ),
        ] {
            for (at, longhand) in values.iter().enumerate() {
                let longhand_pointer = format!("{pointer}/{kind}/{at}");
                self.non_empty(
                    format!("{longhand_pointer}/cssProperty"),
                    &longhand.css_property,
                );
                self.style_value(&format!("{longhand_pointer}/value"), &longhand.value);
            }
        }
        self.non_empty(format!("{pointer}/from/text"), &declaration.from.text);
        self.location(
            &format!("{pointer}/from/location"),
            &declaration.from.location,
        );
    }

    pub(super) fn built_css_cascade(&mut self, cascade: &BuiltCssCascade) {
        if let Some(baseline) = &cascade.support_baseline {
            self.non_empty(
                "/builtCssCascade/supportBaseline/dataVersion",
                &baseline.data_version,
            );
        }
        if cascade.version != 1 {
            self.error(
                "/builtCssCascade/version",
                format!("unsupported built-CSS cascade version {}", cascade.version),
            );
        }
        for (index, keyframes) in cascade.keyframes.iter().enumerate() {
            self.built_keyframes(&format!("/builtCssCascade/keyframes/{index}"), keyframes);
        }
        self.sorted("/builtCssCascade/rules", &cascade.rules, |rule| &rule.id);
        self.sorted(
            "/builtCssCascade/candidateSets",
            &cascade.candidate_sets,
            |set| &set.id,
        );
        let mut layer_names = BTreeSet::new();
        for (index, layer) in cascade.layers.iter().enumerate() {
            let pointer = format!("/builtCssCascade/layers/{index}");
            self.non_empty(format!("{pointer}/name"), &layer.name);
            if !layer_names.insert(layer.name.as_str()) {
                self.error(format!("{pointer}/name"), "duplicate cascade layer");
            }
        }
        let mut all_limits = BTreeSet::new();
        let mut rule_ids = BTreeSet::new();
        for (index, rule) in cascade.rules.iter().enumerate() {
            rule_ids.insert(rule.id.as_str());
            all_limits.extend(rule.match_limits.iter().map(String::as_str));
            self.built_rule(
                &format!("/builtCssCascade/rules/{index}"),
                rule,
                &layer_names,
            );
        }
        for (index, registration) in cascade.registered_properties.iter().enumerate() {
            self.registered_property(
                &format!("/builtCssCascade/registeredProperties/{index}"),
                registration,
            );
        }
        self.candidate_sets(cascade, &rule_ids);
        for (index, sheet) in cascade.unknown_sheets.iter().enumerate() {
            let pointer = format!("/builtCssCascade/unknownSheets/{index}");
            self.non_empty(format!("{pointer}/reason"), &sheet.reason);
            if let Some(href) = &sheet.href {
                self.non_empty(format!("{pointer}/href"), href);
            }
            if index > 0 && cascade.unknown_sheets[index - 1].position >= sheet.position {
                self.error(
                    format!("{pointer}/position"),
                    "unknown sheets must be in strictly increasing document order",
                );
            }
        }
        let listed: BTreeSet<_> = cascade
            .match_limits
            .iter()
            .map(|limit| limit.as_str())
            .collect();
        for limit in all_limits {
            if !listed.contains(limit) {
                self.error(
                    "/builtCssCascade/matchLimits",
                    format!("missing rule match limit {limit:?}"),
                );
            }
        }
    }

    fn built_keyframes(&mut self, pointer: &str, keyframes: &BuiltCssKeyframes) {
        self.non_empty(format!("{pointer}/name"), &keyframes.name);
        self.location(&format!("{pointer}/location"), &keyframes.location);
        self.keyframe_translations(pointer, keyframes);
        for (at, frame) in keyframes.frames.iter().enumerate() {
            if frame.offsets.is_empty()
                || frame
                    .offsets
                    .iter()
                    .any(|offset| !(0.0..=1.0).contains(offset))
            {
                self.error(
                    format!("{pointer}/frames/{at}/offsets"),
                    "keyframe offsets are fractions in [0, 1]",
                );
            }
            // Settled expansion copies these into element styles, so they meet the
            // same rules as the declarations of a style rule.
            for (index, declaration) in frame.declarations.iter().enumerate() {
                self.built_declaration(
                    &format!("{pointer}/frames/{at}/declarations/{index}"),
                    declaration,
                );
            }
        }
        for (at, property) in keyframes.properties.iter().enumerate() {
            let property_pointer = format!("{pointer}/properties/{at}");
            self.non_empty(&property_pointer, property);
            if at > 0 && keyframes.properties[at - 1] >= *property {
                self.error(
                    &property_pointer,
                    "keyframe properties must be sorted and unique",
                );
            }
        }
    }

    fn keyframe_translations(&mut self, pointer: &str, keyframes: &BuiltCssKeyframes) {
        if let Some(start) = &keyframes.unconditional_start_translation
            && (keyframes.properties_unknown
                || !keyframes.properties.iter().any(|p| p == "transform")
                || start.z.is_some()
                || [&start.x, &start.y].iter().any(|axis| {
                    !matches!(axis.unit, LengthUnit::Px | LengthUnit::Rem)
                        || !axis.value.is_finite()
                }))
        {
            self.error(
                    format!("{pointer}/unconditionalStartTranslation"),
                    "a start translation requires known transform writes, finite px or rem axes and no depth",
                );
        }
        if let Some(end) = &keyframes.unconditional_end_translation
            && (keyframes.properties_unknown
                || !keyframes.properties.iter().any(|p| p == "transform")
                || end.z.is_some()
                || [&end.x, &end.y]
                    .iter()
                    .any(|axis| axis.unit != LengthUnit::Px || !axis.value.is_finite()))
        {
            self.error(
                format!("{pointer}/unconditionalEndTranslation"),
                "an endpoint requires known transform writes, finite px axes and no depth",
            );
        }
    }

    fn built_rule(&mut self, pointer: &str, rule: &BuiltCssRule, layer_names: &BTreeSet<&str>) {
        self.non_empty(format!("{pointer}/id"), &rule.id);
        self.non_empty(format!("{pointer}/selector"), &rule.selector);
        if rule.selector_ast.compounds.is_empty() && !rule.selector_ast.parse_error {
            self.error(
                format!("{pointer}/selectorAst/compounds"),
                "must contain at least one compound",
            );
        }
        if !rule.selector_ast.compounds.is_empty()
            && rule.selector_ast.combinators.len() + 1 != rule.selector_ast.compounds.len()
        {
            self.error(
                format!("{pointer}/selectorAst/combinators"),
                "must connect every pair of compounds",
            );
        }
        if let Some(layer) = &rule.layer
            && !layer_names.contains(layer.as_str())
        {
            self.error(
                format!("{pointer}/layer"),
                format!("unknown cascade layer {layer:?}"),
            );
        }
        for (at, when) in rule.when.iter().enumerate() {
            self.media_condition(&format!("{pointer}/when/{at}"), when);
        }
        for (at, limit) in rule.match_limits.iter().enumerate() {
            self.non_empty(format!("{pointer}/matchLimits/{at}"), limit);
        }
        if rule.declarations.is_empty() {
            self.error(format!("{pointer}/declarations"), "must not be empty");
        }
        for (at, declaration) in rule.declarations.iter().enumerate() {
            let declaration_pointer = format!("{pointer}/declarations/{at}");
            if declaration.important != rule.important {
                self.error(
                    format!("{declaration_pointer}/important"),
                    "must match the logical rule importance",
                );
            }
            self.built_declaration(&declaration_pointer, declaration);
        }
    }

    fn media_condition(&mut self, when_pointer: &str, when: &BuiltCssMediaCondition) {
        self.non_empty(format!("{when_pointer}/query"), &when.query);
        for (name, length) in [("minWidth", &when.min_width), ("maxWidth", &when.max_width)] {
            if let Some(length) = length
                && (!length.value.is_finite() || length.value < 0.)
            {
                self.error(
                    format!("{when_pointer}/{name}/value"),
                    "must be a finite nonnegative number",
                );
            }
        }
        for (feature_at, feature) in when.boolean_features.iter().enumerate() {
            self.non_empty(
                format!("{when_pointer}/booleanFeatures/{feature_at}"),
                feature,
            );
        }
        for (limit_at, limit) in when.unsupported.iter().enumerate() {
            self.non_empty(format!("{when_pointer}/unsupported/{limit_at}"), limit);
        }
    }

    fn registered_property(&mut self, pointer: &str, registration: &BuiltCssRegisteredProperty) {
        if !registration.name.starts_with("--") || registration.name.len() <= 2 {
            self.error(
                format!("{pointer}/name"),
                "must be a non-empty CSS custom property name",
            );
        }
        self.non_empty(format!("{pointer}/syntax"), &registration.syntax);
        self.location(&format!("{pointer}/location"), &registration.location);
        if registration.syntax != "*"
            && registration
                .initial_value
                .as_deref()
                .is_none_or(str::is_empty)
        {
            self.error(
                format!("{pointer}/initialValue"),
                "non-universal registrations require an initial value",
            );
        }
    }

    fn candidate_sets(&mut self, cascade: &BuiltCssCascade, rule_ids: &BTreeSet<&str>) {
        let mut set_contents = BTreeSet::new();
        for (index, set) in cascade.candidate_sets.iter().enumerate() {
            let pointer = format!("/builtCssCascade/candidateSets/{index}");
            self.non_empty(format!("{pointer}/id"), &set.id);
            if set.rule_ids.is_empty() {
                self.error(
                    format!("{pointer}/ruleIds"),
                    "must list at least one candidate rule",
                );
            }
            let content: Vec<&str> = set.rule_ids.iter().map(String::as_str).collect();
            if !set_contents.insert(content) {
                self.error(
                    format!("{pointer}/ruleIds"),
                    "duplicate interned candidate set",
                );
            }
            let mut within = BTreeSet::new();
            for (at, id) in set.rule_ids.iter().enumerate() {
                let id_pointer = format!("{pointer}/ruleIds/{at}");
                self.non_empty(&id_pointer, id);
                if !within.insert(id.as_str()) {
                    self.error(&id_pointer, format!("duplicate candidate rule {id:?}"));
                }
                if !rule_ids.contains(id.as_str()) {
                    self.error(
                        &id_pointer,
                        format!("unknown built-CSS cascade rule {id:?}"),
                    );
                }
            }
        }
    }
}
