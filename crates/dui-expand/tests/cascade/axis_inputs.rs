//! Compiled CSS inputs that overlap an existing model winner.
use crate::support::cases::{expand, expand_stylesheet};
use crate::support::model::{element, model, nested_target};
use crate::support::values::{assert_keyword, assert_length_px, style_value};
use dui_core::source_model as sm;
use dui_core::source_model::{
    Element, LengthUnit, StyleProperty as P, StyleSyntax, StyleValue as V,
};
use serde_json::json;
use sha2::{Digest, Sha256};

fn positions(element: &Element, expected: &[&str]) {
    let Some(V::FillLayers { layers }) = style_value(element, P::MaskLayers) else {
        panic!("missing mask layers: {element:#?}");
    };
    assert_eq!(layers.len(), expected.len());
    for (layer, pair) in layers.iter().rev().zip(expected) {
        let position = dui_css::fill::parse_position(pair).expect("control position");
        assert_eq!(layer.position.as_ref(), Some(&position), "{pair}");
    }
}

#[test]
fn each_mask_axis_repeats_independently_from_the_top_layer() {
    let els = expand_stylesheet(
        ".a{mask-image:url(a.svg),url(b.svg),url(c.svg);mask-position:1px 2px;
             --xs:10%, 70%;-webkit-mask-position-x:var(--xs);-webkit-mask-position-y:bottom}
         .b{-webkit-mask-position-x:80%;mask:url(b.svg) 20% 30% no-repeat}
         .c{mask-image:url(c.svg);-webkit-mask-position-x:10px!important;
            -webkit-mask-position-y:20px;mask-position:30px 40px}
         .d{mask-image:url(d.svg);mask-position:20% 30%;-webkit-mask-position-x:top;
            -webkit-mask-position-y:left}
         .e{mask-image:url(e.svg);mask-position:20% 30%;-webkit-mask-position-x:unset}
         .f{-webkit-mask-position-x:20px}
         .g{mask-image:url(g.svg);mask-position:inherit;
            -webkit-mask-position-x:9px;-webkit-mask-position-y:7px}",
        &["a", "b", "c", "d", "e", "f", "g"],
    );
    positions(&els[0], &["10% 100%", "70% 100%", "10% 100%"]);
    positions(&els[1], &["20% 30%"]);
    positions(&els[2], &["10px 40px"]);
    positions(&els[3], &["20% 30%"]);
    positions(&els[4], &["0% 30%"]);
    positions(&els[6], &["9px 7px"]);
    assert!(
        !matches!(style_value(&els[5], P::MaskLayers), Some(V::FillLayers { layers }) if !layers.is_empty())
    );
}

#[test]
fn perspective_components_preserve_their_own_rank_and_origin() {
    let els = expand_stylesheet(
        ".a{-webkit-perspective-origin-x:8px!important;-webkit-perspective-origin-y:6px;
            perspective-origin:20px 30px}
         .b{--pair:15px 33px;-webkit-perspective-origin:var(--pair);
            -webkit-perspective-origin-y:var(--unknown, 44px)}
         .c{perspective-origin:12px 25px;-webkit-perspective-origin-x:bottom;
            -webkit-perspective-origin-y:right}
         .d{-webkit-perspective-origin-y:bottom;-webkit-perspective-origin-x:right}
         .e{perspective-origin:12px 25px;-webkit-perspective-origin-y:unset}
         .f{-webkit-perspective-origin-x:16px}
         main .g{perspective-origin:9px 18px}.g{-webkit-perspective-origin-x:2px}",
        &["a", "b", "c", "d", "e", "f", "g"],
    );
    for (i, x, y) in [(0, 8., 30.), (1, 15., 44.), (2, 12., 25.), (6, 9., 18.)] {
        assert_length_px(&els[i], P::PerspectiveOriginX, x);
        assert_length_px(&els[i], P::PerspectiveOriginY, y);
    }
    for (i, property, expected) in [
        (3, P::PerspectiveOriginX, 100.),
        (3, P::PerspectiveOriginY, 100.),
        (4, P::PerspectiveOriginY, 50.),
    ] {
        assert_eq!(
            style_value(&els[i], property),
            Some(&V::Length {
                value: expected,
                unit: LengthUnit::Percent
            })
        );
    }
    assert_length_px(&els[5], P::PerspectiveOriginX, 16.);
    assert_eq!(style_value(&els[5], P::PerspectiveOriginY), None);
    for (p, source) in [
        (P::PerspectiveOriginX, "-webkit-perspective-origin-x"),
        (P::PerspectiveOriginY, "perspective-origin"),
    ] {
        let mut winners = els[0].style.iter().filter(|d| d.property == p);
        assert!(winners.next().expect("axis").from.text.starts_with(source));
        assert!(winners.next().is_none());
    }
}

#[test]
fn only_a_proven_transition_name_adds_isolation() {
    let els = expand_stylesheet(
        ".a{--tag:Hero;isolation:auto;view-transition-name:var(--tag)}
         .b{--tag:none;view-transition-name:Hero;view-transition-name:var(--tag)}
         .c{view-transition-name:var(--missing)}
         .d{view-transition-name:none!important;view-transition-name:Hero}
         .e{view-transition-name:initial}
         .f{view-transition-name:var(--missing, Hero)}
         .g{view-transition-name:var(--missing, two words)}
         .h{view-transition-name:none;isolation:isolate}",
        &["a", "b", "c", "d", "e", "f", "g", "h"],
    );
    for i in [0, 5, 7] {
        assert_keyword(&els[i], P::Isolation, "isolate");
    }
    for i in [1, 2, 3, 4, 6] {
        assert_eq!(style_value(&els[i], P::Isolation), None, "{}", els[i].id);
    }
    let source = els[0]
        .style
        .iter()
        .find(|d| d.property == P::Isolation)
        .expect("isolation");
    assert!(source.from.text.contains("var(--tag)"));
}

const MASK: &str = "mask-image:linear-gradient(red,blue);mask-position:8px 12px;mask-size:52px 32px;mask-repeat:no-repeat";
const ORIGIN: &str = "perspective:200px;perspective-origin:30px 25px";

/// Give both renderers the same expanded tree, including the backdrop and the
/// descendant whose projection or blending depends on the winner.
fn scene(css: &str) -> sm::SourceModel {
    let probe = element("probe", "div", "probe", vec![], vec![]);
    let target = element("target", "div", "target", vec![probe], vec![]);
    let stage = element("stage", "main", "stage", vec![target], vec![]);
    let mut source = model(stage, vec![], vec![]);
    let file = "styles/app.css";
    let sheet = dui_css::StylesheetFile::parse(file, css.into()).expect("compiled scene");
    source.files.push(sm::SourceFile {
        path: file.into(),
        language: sm::Language::Css,
        sha256: format!("{:x}", Sha256::digest(css.as_bytes())),
        imports: vec![],
    });
    source.built_css_cascade = Some(dui_css::parse_file(&sheet).model);
    expand(&source, Some(1440.)).model
}

fn scene_css(base: &str) -> String {
    let subject = match base {
        MASK => ".target{background-color:#1164ba}",
        ORIGIN => {
            ".probe{width:60px;height:42px;background-color:#1164ba;transform:translate3d(58px,23px,50px)}"
        }
        _ => ".probe{width:200px;height:100px;background-color:#1b8cc5;mix-blend-mode:multiply}",
    };
    format!(
        ".stage{{display:block;position:relative;width:280px;height:180px;background-color:#f5bc61}}\
         .target{{display:block;position:absolute;left:40px;top:40px;width:200px;height:100px;{base}}}\
         .probe{{display:block}}{subject}"
    )
}

fn check_effect(el: &Element, probe: &Element, base: &str, expected: &str) -> Vec<P> {
    assert_length_px(el, P::Width, 200.);
    assert_length_px(el, P::Height, 100.);
    if base == MASK {
        positions(el, &[expected]);
        return vec![P::MaskLayers];
    }
    if base == ORIGIN {
        assert_length_px(el, P::PerspectiveDistance, 200.);
        assert!(matches!(
            style_value(probe, P::Transform),
            Some(V::Transforms { operations }) if !operations.is_empty()
        ));
        let (x, y) = expected.split_once(' ').expect("pair");
        let px = |s: &str| s.trim_end_matches("px").parse().expect("length");
        assert_length_px(el, P::PerspectiveOriginX, px(x));
        assert_length_px(el, P::PerspectiveOriginY, px(y));
        return vec![P::PerspectiveOriginX, P::PerspectiveOriginY];
    }
    assert_keyword(probe, P::BlendMode, "multiply");
    if expected == "Hero" {
        assert_keyword(el, P::Isolation, "isolate");
        vec![P::Isolation]
    } else {
        assert_eq!(style_value(el, P::Isolation), None);
        Vec::new()
    }
}

#[test]
fn compiled_controls() {
    let cases = [
        (
            "-webkit-mask-position-x",
            MASK,
            "96px",
            "58px",
            "8px 12px",
            "96px 12px",
            "58px 12px",
        ),
        (
            "-webkit-mask-position-y",
            MASK,
            "54px",
            "32px",
            "8px 12px",
            "8px 54px",
            "8px 32px",
        ),
        (
            "-webkit-perspective-origin-x",
            ORIGIN,
            "156px",
            "84px",
            "30px 25px",
            "156px 25px",
            "84px 25px",
        ),
        (
            "-webkit-perspective-origin-y",
            ORIGIN,
            "85px",
            "50px",
            "30px 25px",
            "30px 85px",
            "30px 50px",
        ),
        (
            "view-transition-name",
            "--tag:Hero",
            "var(--tag)",
            "none",
            "none",
            "Hero",
            "none",
        ),
    ];
    for (input, base, after, wrong, baseline, winning, other) in cases {
        for (phase, word, expected) in [
            ("absent", None, baseline),
            ("present", Some(after), winning),
            ("wrong", Some(wrong), other),
            ("removed", None, baseline),
            ("restored", Some(after), winning),
        ] {
            let mut css = scene_css(base);
            if let Some(value) = word {
                css.push_str(&format!(".target{{{input}:{value}}}"));
            }
            let model = scene(&css);
            let el = &nested_target(&model, &[0]);
            let probe = nested_target(&model, &[0, 0]);
            let properties = check_effect(el, &probe, base, expected);
            let style = el
                .style
                .iter()
                .filter(|d| properties.contains(&d.property))
                .collect::<Vec<_>>();
            assert_eq!(style.len(), properties.len());
            for d in &style {
                let loc = &d.from.location;
                assert_eq!(d.from.syntax, StyleSyntax::Stylesheet);
                assert_eq!(loc.file, "styles/app.css");
                assert_eq!(
                    css.get(loc.start as usize..loc.end as usize),
                    Some(d.from.text.as_str())
                );
            }
            println!(
                "axis-input {}",
                json!({"input":input,"phase":phase,"css":css,"expected":expected,"model":model,"style":style,"unmodeled":el.unmodeled_style,"issues":el.unresolved_style})
            );
        }
    }
}

// CSS View Transitions 1 §2.1.1 and Compositing 1 §3.4.1. A duplicate
// prevents capture, but both named boxes still isolate their contents at rest.
#[test]
fn duplicate_transition_names_isolate_each_box_only_while_its_name_wins() {
    let cases = expand_stylesheet(
        ".first,.second,.reset,.invalid,.unreadable{view-transition-name:Hero}
         .first{isolation:auto!important}
         .second{view-transition-name:123px}
         .reset{view-transition-name:none}
         .invalid{--bad:one two;view-transition-name:var(--bad)}
         .unreadable{view-transition-name:var(--absent)}
         .class-only{view-transition-class:Hero}",
        &[
            "first",
            "second",
            "reset",
            "invalid",
            "unreadable",
            "class-only",
        ],
    );
    for el in &cases[..2] {
        assert_keyword(el, P::Isolation, "isolate");
        assert_eq!(
            el.style
                .iter()
                .filter(|d| d.property == P::Isolation)
                .count(),
            1
        );
    }
    for el in &cases[2..] {
        assert_eq!(style_value(el, P::Isolation), None, "{}", el.id);
    }
}
