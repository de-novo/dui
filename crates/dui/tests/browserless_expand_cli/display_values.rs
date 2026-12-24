//! Values of `display` with several keywords, substitutions and resets.

use crate::expanded::{expanded_root, final_layout_evidence, find_element_by_class, style_entries};
use crate::fixture::execute_probe_fixture;

#[test]
fn display_multikeyword_and_compat_aliases_resolve_to_union_keywords() {
    for (css, expected) in [
        (
            ".probe{display:inline flex;width:20px;height:10px}",
            "inline-flex",
        ),
        (
            ".probe{display:block flow-root;width:20px;height:10px}",
            "flow-root",
        ),
        (
            ".probe{display:inline flow-root;width:20px;height:10px}",
            "inline-block",
        ),
        (
            ".probe{display:-webkit-flex;width:20px;height:10px}",
            "flex",
        ),
    ] {
        let (directory, _response, report) = execute_probe_fixture(css, "");
        assert_eq!(
            report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
            "{css}: {}",
            report["measurementReads"]
        );
        let root = expanded_root(
            &directory.path().join("expanded.json"),
            "src/routes/login.tsx#LoginCard",
        );
        let probe = find_element_by_class(&root, "probe").expect("probe");
        let display = style_entries(probe, "display");
        assert_eq!(display.len(), 1, "{css}: {display:?}");
        assert_eq!(display[0]["value"]["value"], expected, "{css}: {display:?}");
    }
}

#[test]
fn display_revert_substitution_and_escaped_id_selectors_resolve() {
    for (css, extra_js, expected) in [
        (
            ":root{--results-display:flex}.probe{display:var(--results-display);width:20px;height:10px}",
            "",
            "flex",
        ),
        (
            "#\\#.probe{display:none}.probe{width:20px;height:10px}",
            "",
            "block",
        ),
        (
            "#\\#.probe{display:flex;width:20px;height:10px}",
            "probe.id='#';",
            "flex",
        ),
        (
            ":is(#\\#).probe{display:flex;width:20px;height:10px}",
            "probe.id='#';",
            "flex",
        ),
        (
            "#\\31 23.probe{display:flex;width:20px;height:10px}",
            "probe.id='123';",
            "flex",
        ),
        (
            ":root{--results-display:flex}:is(*, #\\#):is(*, #\\#) .probe{display:var(--results-display);width:20px;height:10px}",
            "",
            "flex",
        ),
        (
            "@layer base,reset;@layer reset{.probe{display:revert-layer;width:20px;height:10px}}@layer base{.probe{display:flex}}",
            "",
            "flex",
        ),
        (
            ".probe{display:flex;width:20px;height:10px}.probe{display:flex grid}",
            "",
            "flex",
        ),
        (
            ".reset *:where(:not(html,iframe,canvas,img,svg,video):not(svg *,symbol *)){display:revert}.probe{width:20px;height:10px}",
            "root.className='reset';",
            "block",
        ),
    ] {
        let (directory, _response, report) = execute_probe_fixture(css, extra_js);
        assert_eq!(
            report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
            "{css}: {}",
            report["measurementReads"]
        );
        let root = expanded_root(
            &directory.path().join("expanded.json"),
            "src/routes/login.tsx#LoginCard",
        );
        let probe = find_element_by_class(&root, "probe").expect("probe");
        let display = style_entries(probe, "display");
        assert_eq!(display.len(), 1, "{css}: {display:?}");
        assert_eq!(display[0]["value"]["value"], expected, "{css}: {display:?}");
    }
}

#[test]
fn unsupported_display_values_keep_layout_reads_unknown() {
    for css in [
        ".probe{display:ruby;width:20px;height:10px}",
        ".probe{display:-webkit-box;width:20px;height:10px}",
    ] {
        let (_directory, _response, report) = execute_probe_fixture(css, "");
        assert_eq!(
            report["measurementReads"]["nonFiniteAnswers"]["count"], 1,
            "{css}: {}",
            report["measurementReads"]
        );
        assert!(
            final_layout_evidence(&report).contains("display is unresolved"),
            "{css}: {}",
            final_layout_evidence(&report)
        );
    }
}
