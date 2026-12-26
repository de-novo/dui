//! Drive the same compiled sheets through the model and the browser evidence.
use crate::support::cases::expand_stylesheet;
use crate::support::values::{assert_keyword, assert_length_px, style_value};
use dui_core::source_model::{LengthUnit, StyleProperty as P, StyleSyntax, StyleValue as V};
use serde_json::json;

fn literal(value: &V) -> String {
    if let V::Length {
        value,
        unit: LengthUnit::Px,
    } = value
    {
        format!("{value}px")
    } else if let V::Length {
        value,
        unit: LengthUnit::Percent,
    } = value
    {
        format!("{value}%")
    } else if let V::Keyword { value } = value {
        value.clone()
    } else if let V::Number { value } = value {
        value.to_string()
    } else {
        panic!("Unexpected winner {value:?}")
    }
}

#[test]
fn compiled_winners() {
    let mut failures = Vec::new();
    for row in include_str!("logical_inputs.tsv")
        .lines()
        .filter(|line| !line.starts_with('#'))
    {
        let fields = row.split('|').collect::<Vec<_>>();
        let [
            id,
            parent,
            context,
            property,
            prior,
            winner,
            wrong,
            physical,
            model,
            old,
            new,
            other,
        ] = fields.as_slice()
        else {
            panic!("bad row {row}")
        };
        let key: P = serde_json::from_value(json!(model)).expect("model property");
        let base = format!(
            "main{{{parent}}} .target{{width:146px;font-size:20px;line-height:24px;font-family:Arial;{context};{property}:{prior}}}"
        );
        for (phase, word, expected) in [
            ("before", None, old),
            ("after", Some(winner), new),
            ("wrong", Some(wrong), other),
            ("removed", None, old),
            ("restored", Some(winner), new),
        ] {
            let mut css = base.clone();
            if let Some(value) = word {
                css.push_str(&format!(" .target{{{property}:{value}}}"));
            }
            let el = &expand_stylesheet(&css, &["target"])[0];
            let style = el
                .style
                .iter()
                .filter(|d| d.from.syntax != StyleSyntax::UserAgent)
                .collect::<Vec<_>>();
            let found = style.iter().find(|d| d.property == key);
            println!(
                "input {}",
                json!({"id":id,"phase":phase,"css":css,"input":property,"physical":physical,"model":model,"expected":expected,"style":style,"unmodeled":el.unmodeled_style,"issues":el.unresolved_style})
            );
            let Some(d) = found else {
                failures.push(format!("{id} {phase} missing {key:?}"));
                continue;
            };
            let loc = &d.from.location;
            if d.from.syntax != StyleSyntax::Stylesheet
                || loc.file != "styles/app.css"
                || css.get(loc.start as usize..loc.end as usize) != Some(d.from.text.as_str())
                || !d
                    .from
                    .text
                    .starts_with(&format!("{property}:{}", word.unwrap_or(prior)))
                || matches!(d.value, V::Unresolved { .. })
                || literal(&d.value) != **expected
                || !el.unmodeled_style.is_empty()
                || !el.unresolved_style.is_empty()
            {
                failures.push(format!(
                    "{id} {phase}: {:?} {} {:?}",
                    d.value, d.from.text, el.unmodeled_style
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn logical_sides_compete_and_reset_independently() {
    let css = "main{scroll-padding-block:11px 13px}
    .target{scroll-margin-inline:6px 7px!important;scroll-margin-right:5px;scroll-margin-left:9px!important;
    scroll-padding-block:inherit;scroll-padding-block:1px -4px;scroll-margin-block:2px;scroll-margin-block:initial}
    .reset{scroll-padding-inline:4px;scroll-padding-inline:unset;scroll-margin-block:5px;scroll-margin-block:1px 2px 3px}";
    let e = expand_stylesheet(css, &["target", "reset"]);
    for (key, n) in [
        (P::ScrollMarginRight, 7.),
        (P::ScrollMarginLeft, 9.),
        (P::ScrollPaddingTop, 11.),
        (P::ScrollPaddingBottom, 13.),
        (P::ScrollMarginTop, 0.),
        (P::ScrollMarginBottom, 0.),
    ] {
        assert_length_px(&e[0], key, n);
    }
    assert_keyword(&e[1], P::ScrollPaddingLeft, "auto");
    assert_length_px(&e[1], P::ScrollMarginBottom, 5.);
}

#[test]
fn whitespace_longhands_take_only_their_own_part() {
    for (css, expected) in [
        ("white-space:pre;white-space-collapse:initial", "nowrap"),
        (
            "white-space:normal;white-space-collapse:inherit",
            "pre-wrap",
        ),
        ("white-space:normal;text-wrap-mode:unset", "nowrap"),
        ("white-space:normal;text-wrap-mode:var(--missing)", "nowrap"),
        ("white-space:pre;--m:invalid;text-wrap-mode:var(--m)", "pre"),
        (
            "white-space:normal;text-wrap-mode:nowrap!important;text-wrap:wrap",
            "nowrap",
        ),
        (
            "white-space-collapse:collapse!important;white-space:pre",
            "nowrap",
        ),
        ("text-wrap-mode:nowrap;white-space:normal", "normal"),
        ("--s:wrap preserve;white-space:var(--s)", "pre-wrap"),
        (
            "white-space:pre;text-wrap-mode:invalid;white-space-collapse:nonsense",
            "pre",
        ),
    ] {
        let sheet = format!("main{{white-space:pre}}.target{{{css}}}");
        let el = &expand_stylesheet(&sheet, &["target"])[0];
        assert_keyword(el, P::WhiteSpace, expected);
        assert!(
            el.unmodeled_style.is_empty(),
            "{css}: {:?}",
            el.unmodeled_style
        );
    }
}

#[test]
fn unsupported_composition_cannot_leave_a_stale_keyword() {
    let e = expand_stylesheet(
        ".target{white-space:pre;white-space-collapse:preserve-breaks}",
        &["target"],
    );
    assert!(matches!(
        style_value(&e[0], P::WhiteSpace),
        Some(V::Unresolved { .. })
    ));
    assert!(
        e[0].unmodeled_style
            .iter()
            .any(|d| d.css_property == "white-space-collapse")
    );
}

#[test]
fn legacy_clamp_requires_a_proven_vertical_box() {
    let css = ".target,.wrong{display:-webkit-box;overflow:hidden;-webkit-line-clamp:var(--fallback,2)!important;-webkit-line-clamp:3}
    .target{-webkit-box-orient:vertical;-webkit-line-clamp:0!important}
    .wrong{-webkit-box-orient:horizontal}";
    let e = expand_stylesheet(css, &["target", "wrong"]);
    assert_eq!(
        style_value(&e[0], P::MaxLines),
        Some(&V::Number { value: 2. })
    );
    assert_keyword(&e[0], P::BlockEllipsis, "ellipsis");
    assert!(style_value(&e[1], P::MaxLines).is_none());
    assert!(
        e[1].unmodeled_style
            .iter()
            .any(|d| d.css_property == "-webkit-line-clamp")
    );
}

#[test]
fn invalid_substitution_resets_both_sides() {
    let css = ".target{--bad:2px -3px;scroll-padding-inline:4px;scroll-padding-inline:var(--bad);
        scroll-margin-block:7px;scroll-margin-block:var(--absent)}";
    let e = expand_stylesheet(css, &["target"]);
    for p in [P::ScrollPaddingLeft, P::ScrollPaddingRight] {
        assert_keyword(&e[0], p, "auto");
    }
    for p in [P::ScrollMarginTop, P::ScrollMarginBottom] {
        assert_length_px(&e[0], p, 0.);
    }
}
