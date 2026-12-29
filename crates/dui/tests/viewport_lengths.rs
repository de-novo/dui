//! Viewport lengths of a page with a stable gutter, from its HTML to its boxes.
//!
//! `100vw` is the width without the gutter (CSS Values 4 §6.1.2.1), as Chrome 159.0.8154.112 on
//! Linux measures it for scrollbars of 15 and 10 px (2026-12-30, #2252). Every expected width
//! below is counted from that rule. That media conditions keep the whole width is from the same
//! section and has not been measured.

use dui_core::source_model::{self as sm, ScrollbarType::Classic, ScrollbarType::Overlay};
use dui_expand::{ExpandOptions, InputValues, MediaEnvironment, Viewport, expand_model};
use dui_lang_html::extract_with_assets;
use dui_layout::{BoxNode, DeterministicTextMeasurer, LayoutInput, layout_model};

const SIZES: [(f64, f64); 2] = [(1440.0, 920.0), (390.0, 844.0)];
const CLASSIC: Option<sm::ScrollbarEnvironment> = Some(sm::ScrollbarEnvironment {
    kind: Classic,
    auto_thickness: Some(15.0),
    thin_thickness: Some(10.0),
});
const OVERLAY: Option<sm::ScrollbarEnvironment> = Some(sm::ScrollbarEnvironment {
    kind: Overlay,
    auto_thickness: None,
    thin_thickness: None,
});

/// The boxes of a page: `head` goes into its style sheet and `html` onto its root element.
struct Page {
    model: sm::SourceModel,
    root: BoxNode,
}

impl Page {
    fn of(
        page: (&str, &str, &str),
        scrollbar: Option<sm::ScrollbarEnvironment>,
        size: (f64, f64),
    ) -> Self {
        Self::expanded(page, scrollbar, size, false)
    }

    /// `executed` expands the page as one that ran, where the root's own size sets `rem`.
    fn expanded(
        (head, html, body): (&str, &str, &str),
        scrollbar: Option<sm::ScrollbarEnvironment>,
        (width, height): (f64, f64),
        executed: bool,
    ) -> Self {
        let dir = tempfile::tempdir().expect("a directory");
        let text = format!(
            "<!doctype html><html {html}><head><title>Page</title><style>
            body{{margin:0;font:16px/20px sans-serif}} {head}</style></head><body>{body}</body></html>"
        );
        std::fs::write(dir.path().join("index.html"), text).expect("the page");
        let model = extract_with_assets(dir.path(), "index.html".as_ref())
            .expect("extract")
            .model;
        let component = "index.html#document";
        let mut values = InputValues::default();
        values.environment.scrollbar = scrollbar;
        let options = ExpandOptions {
            component: component.into(),
            values,
            viewport: Some(Viewport {
                width,
                height: Some(height),
                initial_font_size: 16.0,
                color_scheme: None,
                media: MediaEnvironment::default(),
            }),
            root_font_size: None,
            settled_execution: executed,
            proven_container_inline_sizes: Default::default(),
        };
        let model = expand_model(&model, &options).expect("expand").model;
        let input = LayoutInput {
            component: component.into(),
            width,
            height,
            root_font_size: None,
            font_scale: None,
            zoom: None,
            color_scheme: None,
        };
        let tree = layout_model(&model, &input, &mut DeterministicTextMeasurer::default())
            .expect("layout");
        Self {
            model,
            root: tree.root,
        }
    }

    fn node(&self, id: &str) -> &BoxNode {
        fn element<'a>(node: &'a sm::Node, id: &str) -> Option<&'a sm::Element> {
            let own = match node {
                sm::Node::Element(element) => Some(element),
                _ => None,
            };
            let named = |element: &&sm::Element| matches!(element.props.get("id"), Some(sm::Expr::Literal { value }) if value == id);
            own.filter(named)
                .or_else(|| node.children().iter().find_map(|child| element(child, id)))
        }
        fn find<'a>(node: &'a BoxNode, id: &str) -> Option<&'a BoxNode> {
            (node.id == id)
                .then_some(node)
                .or_else(|| node.children.iter().find_map(|child| find(child, id)))
        }
        let id = &element(&self.model.components[0].root, id).expect(id).id;
        find(&self.root, id).expect(id)
    }

    fn assert_widths(&self, expected: &[(&str, f64)], about: &str) {
        for (id, width) in expected {
            let got = self.node(id).width;
            assert!(
                (got - width).abs() <= 0.02,
                "{id} is {got} and not {width} wide {about}"
            );
        }
    }
}

const FORMS: &str = "
    #vw{width:50vw} #svw{width:50svw} #lvw{width:50lvw} #dvw{width:50dvw}
    #vmin{width:50vmin} #vmax{width:50vmax}
    #calc{width:calc(50vw - 10px)} #math{width:min(50vw, 2000px)}
    #clamp{width:clamp(10px, 50vw, 2000px)}
    :root{--half:50vw} #var{width:var(--half)} #var-calc{width:calc(var(--half) + 2px)}
    #font{font-size:5vw} #font-calc{font-size:calc(1vw + 10px)} .em{width:2em}
    #from{width:50vw} #inherit{width:inherit}
     #percent{width:50%} #height{width:50vh}";
const BOXES: &str = "
    <div id=vw></div><div id=svw></div><div id=lvw></div><div id=dvw></div>
    <div id=vmin></div><div id=vmax></div>
    <div id=calc></div><div id=math></div><div id=clamp></div>
    <div id=var></div><div id=var-calc></div>
    <div id=font><div id=font-em class=em></div></div>
    <div id=font-calc><div id=calc-em class=em></div></div>
    <div id=from><div id=inherit></div></div><div id=percent></div><div id=height></div>";

fn widths(unit: f64, height: f64) -> Vec<(&'static str, f64)> {
    let half = unit / 2.0;
    let (small, large) = (unit.min(height) / 2.0, unit.max(height) / 2.0);
    let mut out = vec![
        ("vmin", small),
        ("vmax", large),
        ("calc", half - 10.0),
        ("var-calc", half + 2.0),
        ("font-em", unit / 10.0),
        ("calc-em", unit / 50.0 + 20.0),
        ("height", height / 2.0),
    ];
    out.extend(
        [
            "vw", "svw", "lvw", "dvw", "math", "clamp", "var", "from", "inherit", "percent",
        ]
        .map(|id| (id, half)),
    );
    out
}

#[test]
fn every_form_of_a_viewport_length_leaves_the_gutter_out() {
    for size in SIZES {
        for (root, scrollbar, gutter) in [
            ("scrollbar-gutter:stable", CLASSIC, 15.0),
            (
                "scrollbar-gutter:stable;scrollbar-width:thin",
                CLASSIC,
                10.0,
            ),
            ("scrollbar-gutter:stable both-edges", CLASSIC, 30.0),
            ("scrollbar-gutter:auto", CLASSIC, 0.0),
            ("scrollbar-gutter:stable;scrollbar-width:none", CLASSIC, 0.0),
            ("scrollbar-gutter:stable", OVERLAY, 0.0),
            ("", CLASSIC, 0.0),
            ("", None, 0.0),
        ] {
            let head = format!("html{{{root}}} {FORMS}");
            let expected = widths(size.0 - gutter, size.1);
            let page = Page::of((&head, "", BOXES), scrollbar, size);
            page.assert_widths(&expected, &format!("with {root:?} at {size:?}"));
        }
    }
}

/// The gutter is the one that the root element ends up with, wherever that is declared.
#[test]
fn the_cascade_of_the_root_decides_the_gutter() {
    let size = SIZES[0];
    for (head, html, gutter) in [
        ("", "style='scrollbar-gutter:stable'", 15.0),
        (
            "html{scrollbar-gutter:stable}",
            "style='scrollbar-gutter:auto'",
            0.0,
        ),
        (
            "html{scrollbar-gutter:stable!important}",
            "style='scrollbar-gutter:auto'",
            15.0,
        ),
        (".on{scrollbar-gutter:stable}", "class=on", 15.0),
        (".on{scrollbar-gutter:stable}", "", 0.0),
        (":root{--g:stable;scrollbar-gutter:var(--g)}", "", 15.0),
        (
            "@media (min-width:1440px){html{scrollbar-gutter:stable}}",
            "",
            15.0,
        ),
        (
            "@media (min-width:1441px){html{scrollbar-gutter:stable}}",
            "",
            0.0,
        ),
        // It stays with the box of the body.
        ("body{scrollbar-gutter:stable}", "", 0.0),
    ] {
        let head = format!("{head} {FORMS}");
        let page = Page::of((&head, html, BOXES), CLASSIC, size);
        let expected = [
            ("vw", (1440.0 - gutter) / 2.0),
            ("font-em", (1440.0 - gutter) / 10.0),
        ];
        page.assert_widths(&expected, &format!("with {head:.60?} and {html:?}"));
    }
}

/// The size that `rem` counts from is such a length as well.
#[test]
fn a_root_font_size_in_vw_leaves_the_gutter_out() {
    for size in SIZES {
        for value in ["2vw", "calc(1vw + 4px)"] {
            let head =
                format!("html{{scrollbar-gutter:stable;font-size:{value}}} #rem{{width:10rem}}");
            let page = Page::expanded((&head, "", "<div id=rem></div>"), CLASSIC, size, true);
            let unit = (size.0 - 15.0) / 100.0;
            let font = if value.starts_with("calc") {
                unit + 4.0
            } else {
                2.0 * unit
            };
            page.assert_widths(
                &[("rem", 10.0 * font)],
                &format!("with {value} at {size:?}"),
            );
        }
    }
}

#[test]
fn a_media_condition_counts_the_gutter_in_and_a_container_condition_does_not() {
    for size in SIZES {
        let (whole, unit) = (size.0, size.0 - 15.0);
        let head = format!(
            "html{{scrollbar-gutter:stable}} div{{width:1px}}
            @media (min-width:{whole}px){{#media{{width:7px}}}}
            @media (min-width:{}px){{#wider{{width:7px}}}}
            #holder{{width:50vw;container-type:inline-size}}
            @container (min-width:{}px){{#inside{{width:7px}}}}
            @container (min-width:{}px){{#over{{width:7px}}}}",
            whole + 1.0,
            unit / 2.0,
            unit / 2.0 + 1.0,
        );
        let body = "<div id=media></div><div id=wider></div>
            <div id=holder><div id=inside></div><div id=over></div></div>";
        let page = Page::of((&head, "", body), CLASSIC, size);
        let expected = [
            ("media", 7.0),
            ("wider", 1.0),
            ("inside", 7.0),
            ("over", 1.0),
        ];
        page.assert_widths(&expected, &format!("at {size:?}"));
    }
}

/// Nothing is left out where the gutter is not known, and each length says so.
#[test]
fn a_length_beside_an_unknown_gutter_is_not_proven() {
    let no_thickness = sm::ScrollbarEnvironment {
        auto_thickness: None,
        ..CLASSIC.expect("a scrollbar")
    };
    let reason = "width: the gutter that viewport units leave out is not proven";
    for size in SIZES {
        for scrollbar in [None, Some(no_thickness)] {
            let head = format!("html{{scrollbar-gutter:stable}} {FORMS}");
            let page = Page::of((&head, "", BOXES), scrollbar, size);
            for id in [
                "vw", "svw", "lvw", "dvw", "vmin", "vmax", "calc", "math", "clamp",
            ] {
                let node = page.node(id);
                assert!(
                    node.unresolved.iter().any(|r| r == reason),
                    "{id}: {node:?}"
                );
            }
            page.assert_widths(
                &[("vw", size.0 / 2.0), ("height", size.1 / 2.0)],
                "without a gutter",
            );
            assert_eq!(page.node("height").unresolved, Vec::<String>::new());
        }
    }
}
