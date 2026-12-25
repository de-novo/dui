//! Owns building a sheet from stylesheets: reading them, ranking their rules and resolving the
//! custom properties of the document root.

use super::{
    rule_index::RuleIndex,
    selector_subject::{Selector, Subject},
    sheet::{Sheet, ThemeClasses},
    stylesheet_reader::StylesheetReader,
    theme_dependence::dependent_names,
    theme_selectors::theme_rule_selector,
};
use crate::compiled_display;
use crate::style::cascade::{IndependentStylesheet, parse_independent_files};
use crate::syntax::File;
use dui_core::source_model as m;
use dui_css::syntax::LayerTree;
use std::collections::BTreeMap;

// A sheet's parsed rules never change. Preserve the original first-match
// lookup for repeated IDs, and exclude an ID if any occurrence targets a
// pseudo-element. A missing ID must remain distinct from an excluded one.
fn index_cascade_rules(rules: &[m::BuiltCssRule]) -> BTreeMap<String, Option<usize>> {
    let mut index = BTreeMap::new();
    for (position, rule) in rules.iter().enumerate() {
        if dui_css::rule_targets_pseudo_element(rule) {
            index.insert(rule.id.clone(), None);
        } else {
            index.entry(rule.id.clone()).or_insert(Some(position));
        }
    }
    index
}

pub(crate) fn has_structural_error(f: &File) -> bool {
    dui_css::syntax::has_structural_error(&f.src, f.tree.root_node())
}

impl<'a> Sheet<'a> {
    /// `order` holds, for each file, whether its order is tied and the group it is tied in.
    pub(super) fn parse(
        files: &[&'a File],
        order: &[(bool, u32)],
        width: Option<u32>,
        root_attribute: Option<(&str, &str)>,
        complete_bundle: bool,
        theme_classes: ThemeClasses,
    ) -> Result<Self, String> {
        if files.is_empty() || files.len() != order.len() {
            return Err("built CSS input is empty or missing file order evidence".into());
        }
        let inputs: Vec<_> = files
            .iter()
            .zip(order)
            .map(|(file, (order_tied, order_group))| IndependentStylesheet {
                file: *file,
                order_tied: *order_tied,
                order_group: *order_group,
            })
            .collect();
        let cascade = parse_independent_files(&inputs);
        let mut sheet = Self {
            cascade_rules: index_cascade_rules(&cascade.model.rules),
            complete_bundle,
            // Parse-time drops are correct per CSS Syntax but never silent: carry each one
            // as a model diagnostic so the expansion output records the evidence.
            diagnostics: cascade.drops.clone(),
            cascade,
            unparseable_stylesheets: vec![],
            display_classes: if complete_bundle {
                files
                    .iter()
                    .flat_map(|file| compiled_display::class_rules(file))
                    .collect()
            } else {
                vec![]
            },
            viewport_width: width,
            document_vars: BTreeMap::new(),
            root_attribute: root_attribute.map(|(key, value)| (key.to_owned(), value.to_owned())),
            horizontal_block: true,
            rules: BTreeMap::new(),
            rule_index: BTreeMap::new(),
            custom_rules: BTreeMap::new(),
            registered_vars: BTreeMap::new(),
            selectors: BTreeMap::from([(
                "",
                vec![Selector {
                    text: "",
                    subject: Subject::Unknown,
                }],
            )]),
            theme_classes,
            dark_document_vars: BTreeMap::new(),
            light_document_vars: BTreeMap::new(),
        };
        let mut layers = LayerTree::default();
        for (file, order) in files.iter().zip(order) {
            StylesheetReader::new(file, *order, &mut sheet, &mut layers).read();
        }
        sheet.rank_rules(&layers.post_order_ranks());
        sheet.rule_index = sheet
            .rules
            .iter()
            .map(|(property, rules)| (*property, RuleIndex::of(rules, &sheet.selectors)))
            .collect();
        sheet.resolve_document_vars();
        Ok(sheet)
    }

    /// Replace layer ids by their cascade rank and number rules in source order. Rules of files
    /// whose order is tied share the number of the first rule of their group.
    fn rank_rules(&mut self, layer_ranks: &[usize]) {
        for rules in self
            .rules
            .values_mut()
            .chain(self.custom_rules.values_mut())
        {
            let mut tied_first = BTreeMap::new();
            for (index, rule) in rules.iter_mut().enumerate() {
                if rule.layer != usize::MAX
                    && let Some(&rank) = layer_ranks.get(rule.layer)
                {
                    rule.layer = rank;
                }
                rule.cascade_order = if rule.order_tied {
                    *tied_first.entry(rule.order_group).or_insert(index)
                } else {
                    index
                };
            }
        }
    }

    fn resolve_document_vars(&mut self) {
        let vars = self.document_custom_vars(None);
        let dark = self.document_custom_vars(Some(m::ColorScheme::Dark));
        let light = self.document_custom_vars(Some(m::ColorScheme::Light));
        let dependent = dependent_names(&vars, &[&dark, &light], &self.custom_rules);
        for rule in self.rules.values_mut().flatten() {
            rule.theme_sensitive = dependent.reads(rule.value);
        }
        self.document_vars = vars;
        if self.has_theme_evidence() {
            self.dark_document_vars = dark;
            self.light_document_vars = light;
        }
    }

    /// Whether some custom property is declared for one color theme.
    fn has_theme_evidence(&self) -> bool {
        self.custom_rules.values().flatten().any(|rule| {
            rule.when
                .as_ref()
                .is_some_and(|when| when.color_scheme.is_some())
                || (self.theme_classes.dark && theme_rule_selector(rule.selectors, "dark"))
                || (self.theme_classes.light && theme_rule_selector(rule.selectors, "light"))
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::style::built::{
        Sheet, ThemeClasses,
        sheet::UnparseableStylesheet,
        test_support::{apply_built, resolved_color},
    };

    #[test]
    fn cascade_index_preserves_first_match_and_excludes_pseudo_ids_in_either_order() {
        let mut parser = tree_sitter::Parser::new();
        let file = crate::syntax::parse_file(
            "bundle.css",
            ".card { width: 12px } .card::before { width: 32px }".to_owned(),
            &mut parser,
        )
        .expect("parse");
        let sheet = Sheet::new(&file, None, None, ThemeClasses::default()).expect("sheet");
        let rules = &sheet.cascade.model.rules;
        let [element, pseudo] = rules.as_slice() else {
            panic!("expected an element rule and a pseudo-element rule");
        };
        assert_eq!(sheet.cascade_rules.get(&element.id), Some(&Some(0)));
        assert_eq!(sheet.cascade_rules.get(&pseudo.id), Some(&None));
        assert!(!sheet.cascade_rules.contains_key("missing"));

        let mut repeated = pseudo.clone();
        repeated.id.clone_from(&element.id);
        for pair in [
            [element.clone(), repeated.clone()],
            [repeated, element.clone()],
        ] {
            assert_eq!(super::index_cascade_rules(&pair)[&element.id], None);
        }
        let duplicates = [element.clone(), element.clone()];
        assert_eq!(
            super::index_cascade_rules(&duplicates)[&element.id],
            Some(0)
        );
    }

    fn parse_built(
        css: &str,
    ) -> (
        bool,
        Vec<UnparseableStylesheet>,
        Vec<dui_core::source_model::Diagnostic>,
    ) {
        let mut parser = tree_sitter::Parser::new();
        let file =
            crate::syntax::parse_file("bundle.css", css.to_owned(), &mut parser).expect("parse");
        let structural = super::has_structural_error(&file);
        let sheet = Sheet::new(&file, None, None, ThemeClasses::default())
            .expect("built CSS parsing must never abort");
        (
            structural,
            sheet.unparseable_stylesheets().to_vec(),
            sheet.diagnostics().to_vec(),
        )
    }

    fn assert_recovers(cases: &[&str]) {
        for css in cases {
            let (structural, unreadable, _) = parse_built(css);
            assert!(
                !structural && unreadable.is_empty(),
                "expected clean recovery for: {css} (structural={structural}, unreadable={unreadable:?})"
            );
        }
    }

    fn assert_parse_error(cases: &[&str]) {
        for css in cases {
            let (structural, unreadable, diags) = parse_built(css);
            assert!(
                structural
                    && !unreadable.is_empty()
                    && diags.iter().any(|d| d.code == "unparseable-built-css"),
                "expected non-fatal unparseable marker for: {css} (structural={structural}, unreadable={unreadable:?}, diags={diags:?})"
            );
        }
    }

    #[test]
    fn drops_what_is_no_declaration_and_names_it() {
        for (css, dropped) in [
            (".icon{background-image:url(../media/icon-a.svg);)}", ")"),
            (".a{color:red;)}", ")"),
            (".card{color:#123456;broken}", "broken"),
            (
                ".a{--color-Organic Search:red}",
                "--color-Organic Search:red",
            ),
        ] {
            assert_recovers(&[css]);
            let (_, _, diagnostics) = parse_built(css);
            let named = format!(": {dropped} is no declaration; a browser drops it");
            assert!(
                diagnostics.iter().any(|one| {
                    one.code == "invalid-css-declaration" && one.message.ends_with(&named)
                }),
                "{css}: {diagnostics:?}"
            );
        }
    }

    #[test]
    fn recovers_named_container_queries() {
        assert_recovers(&[
            "@container status (width>=88px){.note{display:block}}.card{color:#123456}",
            "@container sidebar (min-width: 400px){.note{display:block}}",
            "@container --panel-box (width>=88px) and (height>=40px){.note{display:block}}",
            "@container _card_1 not (width>=88px){.note{display:block}}",
            "@container content (width>=88px){.note{display:block}}",
            "@container content (min-width: 1px){.note{display:block}}",
        ]);
        assert_parse_error(&[
            "@container none (width>=88px){.note{display:block}}",
            "@container NONE (width>=88px){.note{display:block}}",
            "@container and (width>=88px){.note{display:block}}",
            "@container or (width>=88px){.note{display:block}}",
            "@container 123 (width>=88px){.note{display:block}}",
            "@container status(width>=88px){.note{display:block}}",
            "@container status (width>=88px{.note{display:block}}",
            "@foo status (width>=88px){.note{display:block}}",
            "@media status (width>=88px){.note{display:block}}",
        ]);
    }

    #[test]
    fn recovers_unquoted_url_declarations() {
        assert_recovers(&[
            "@font-face{font-family:Sans;src:url(../media/font-abc123.woff2)format(\"woff2\");font-display:swap}.card{color:#112233}",
            "@font-face{src:url(../media/font-abc123.woff2) format('woff2')}",
            "@font-face{src:local(\"Sans\"),url(../media/a.woff2)format(\"woff2\"),url(../../media/b.woff)format(\"woff\")}",
            ".icon{background-image:url(../media/icon-a.svg)}.card{padding:8px}",
            ".icon{background-image:url(../media/icon-a.svg);color:#112233}",
            ".icon{background-image:url(./icon-b.svg)}",
            ".icon{background-image:url(../icon-c.svg) !important}",
            ".icon{background-image:url( ../icon-d.svg )}",
            // CSS Syntax Level 3: `;` is an ordinary code point inside an unquoted url-token,
            // so a browser reads this declaration as valid.
            ".icon{background-image:url(../media/icon-a.svg;)}",
            // Token-level valid; only the value or descriptor grammar is wrong, which the
            // syntax pass does not judge (the quoted forms behave the same).
            "@font-face{src:url(\"../media/font.woff2\")bogus(\"woff2\")}",
            "@font-face{src:url(../media/font.woff2)bogus(\"woff2\")}",
            ".a{background-image:url(\"../media/icon.svg\") color:red}",
            ".a{background-image:url(../media/icon.svg) color:red}",
        ]);
        assert_parse_error(&[
            ".icon{background-image:url(../media/icon-a.svg}",
            ".icon{background-image:url(../media/icon-a.svg;color:red}",
            "@font-face{src:url(../media/font.woff2)format(\"woff2\"}",
            "@font-face{src:url(../media/font.woff2)format(\"woff2\";font-weight:400}",
            ".icon{background-image:url(../media/icon-a.svg))}",
            ".icon{background-image:url (../media/icon-a.svg)}",
            ".a{color:red)format(\"woff2\")}",
            ".a{color:foo(../media/icon.svg)}",
            ".a{background-image:url(\"../media/icon.svg\"}",
            ".a{background-image:url(\"../media/icon.svg\") )}",
        ]);
    }

    #[test]
    fn recovers_empty_var_fallbacks() {
        assert_recovers(&[
            ".x{transform:var(--tw-rotate-x, ) var(--tw-rotate-y, )}",
            ".x{color:var(--missing, )}",
        ]);
    }

    #[test]
    fn recovers_non_ascii_codepoints_inside_escaped_class_names() {
        assert_recovers(&[".after\\:content-\\[\\'−\\'\\]:after{content:var(--tw-content)}"]);
    }

    #[test]
    fn recovers_attribute_case_sensitivity_flags() {
        assert_recovers(&[
            ".prose :where(ol[type=A s]):not(:where([class~=not-prose] *)){list-style-type:upper-alpha}ol[type=a s]{list-style-type:lower-alpha}",
            "ol[type=\"a\" i]{color:#112233}",
            "ol[type=\"a\"i]{color:#112233}",
            "ol[type=A S]{color:#445566}",
            "ol[class*=item I]{color:#778899}",
        ]);
        assert_parse_error(&[
            "ol[type=A bogus]{color:red}",
            "ol[type=A s s]{color:red}",
            "ol[type s]{color:red}",
            "ol[type=A s{color:red}",
        ]);
    }

    #[test]
    fn recovers_escaped_space_in_not_attribute_selector() {
        assert_recovers(&[
            ".box[data-dir=vertical]:not([class^=h-]):not([class*=\\ h-]){align-self:stretch}.card{color:#123456}",
            ":not([class*=\\ h-]){height:10px}",
            ".a:not([class*=\\ h-]) .b{height:10px}",
            ".a:not([class*=\\ h-]),.b{height:10px}",
            ".a:not([data-tag=\\ lead]){height:10px}",
            ".a:not([class*=\\20 h-]){height:10px}",
        ]);
        assert_parse_error(&[
            ".a]){color:red}",
            ".a:hover]){color:red}",
            ".a:not(.b)]){color:red}",
            ".a:not([class*=\\ h-){height:10px}",
            ".a:not([class*=\\ h-]{height:10px}",
            ".a:not([class*=\\ h-])]){height:10px}",
            ".a:not([class*=\\ h-;]){height:10px}",
        ]);
    }

    #[test]
    fn skips_remote_imports_and_records_diagnostics() {
        for (css, url, start, column) in [
            (
                "@import \"https://cdn.example.com/font.css\";.card{color:#123456}",
                "https://cdn.example.com/font.css",
                9,
                10,
            ),
            (
                "@import url(http://cdn.example.com/font.css);.card{color:#123456}",
                "http://cdn.example.com/font.css",
                12,
                13,
            ),
        ] {
            let mut parser = tree_sitter::Parser::new();
            let file = crate::syntax::parse_file("bundle.css", css.to_owned(), &mut parser)
                .expect("parse");
            let sheet = Sheet::new(&file, None, None, ThemeClasses::default())
                .expect("remote import must not reject the bundle");
            assert_eq!(sheet.diagnostics().len(), 1);
            let diagnostic = &sheet.diagnostics()[0];
            assert_eq!(diagnostic.code, "remote-stylesheet-import");
            assert_eq!(diagnostic.message, url);
            let location = diagnostic.location.as_ref().expect("import location");
            assert_eq!(location.file, "bundle.css");
            assert_eq!(location.line, 1);
            assert_eq!(location.column, column);
            assert_eq!(location.start, start);
        }
    }

    #[test]
    fn recovers_escaped_attribute_in_functional_pseudo_classes() {
        assert_recovers(&[
            ":where([class^=ui-],[class*=\\ ui-]),:where([class^=ui-],[class*=\\ ui-]):before,:where([class^=ui-],[class*=\\ ui-]):after{box-sizing:border-box}",
            ":is([class^=ui-],[class*=\\ ui-]){color:#123456}",
            ":has([class*=\\ ui-]){color:#123456}",
        ]);
    }

    #[test]
    fn recovers_grid_named_line_lists_and_bracketed_declaration_values() {
        assert_recovers(&[
            ".grid{grid-template-columns:[main-start sidebar-end] 1fr [main-end]}",
            ".track::-webkit-slider-runnable-track{border:1px solid [object Object];cursor:pointer}",
        ]);
        let el = apply_built(
            ".x{border:1px solid [object Object];color:#123456}",
            "export function A() { return <div className=\"x\" />; }",
            "div",
            Some("x"),
        );
        assert_eq!(
            resolved_color(&el),
            Some(dui_core::source_model::StyleValue::Color {
                value: "#123456".into(),
                css: None,
            })
        );
    }

    #[test]
    fn css_nesting_does_not_leak_nested_selector_as_top_level() {
        let el = apply_built(
            ".parent{.child{color:#ff0000}}",
            "export function A() { return <span className=\"child\" />; }",
            "span",
            Some("child"),
        );
        assert!(
            !matches!(
                resolved_color(&el),
                Some(dui_core::source_model::StyleValue::Color { .. })
            ),
            "nested rule must not resolve as a top-level .child match: {:?}",
            el.style
        );
    }

    #[test]
    fn scope_starting_style_and_modern_color_functions_never_abort() {
        assert_recovers(&[
            "@scope(:root:not([data-theme=light])) to ([data-theme=light]){.x{color:#112233}}",
            "@starting-style{.x{opacity:0}}",
            "@supports (color:oklch(from red l c h)){.x{color:oklch(from red l c h)}}",
            ".x{color:color-mix(in oklch,#fff 50%,#000);background:light-dark(#fff,#000)}",
        ]);
    }

    #[test]
    fn records_broken_rules_declarations_and_unbundled_imports_without_aborting() {
        assert_parse_error(&[
            ".card{color:#123456",
            ".card{color:}",
            "@container status (width>=88px){.note{color:}}",
        ]);
        for css in [
            "@import \"./missing.css\";@container status (width>=88px){.note{display:block}}",
            "@import url('../missing.css');.card{color:#123456}",
        ] {
            let (_, unreadable, diags) = parse_built(css);
            assert!(
                !unreadable.is_empty()
                    && diags
                        .iter()
                        .any(|d| d.code == "unbundled-stylesheet-import"),
                "expected non-fatal unbundled import marker for: {css}"
            );
        }
    }
}
