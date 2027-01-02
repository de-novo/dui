use super::*;
use gpui::{PlatformTextSystem, TextSystem, px};
use std::{borrow::Cow, cell::Cell, rc::Rc};

mod layout;

#[test]
fn a_range_must_not_split_a_grapheme_or_keep_an_earlier_partial_change() {
    with_web_fonts(|system| {
        let style = style("system-ui");
        let text = "a\u{301}bcde";
        let (runs, _) = select_runs(system, text, &style, true);
        let mut line = web_line::shape(system, text, 16.0, &runs);
        let id = system.resolve_font(&runs[0].font);
        let original = line.clone();
        let first = 0..1;
        assert_eq!(
            apply(
                &mut line,
                std::slice::from_ref(&first),
                id,
                &style.font,
                |_| panic!("inside grapheme")
            ),
            Substitution::PackagedAdvance
        );
        let mut parts = Vec::new();
        assert_eq!(
            apply(&mut line, &[3..4, 5..7], id, &style.font, |part| {
                parts.push(part.to_owned());
                (part == "b").then_some(30.0)
            }),
            Substitution::PackagedAdvance
        );
        assert_eq!(parts, ["b", "de"]);
        for i in 0..=text.len() {
            assert_eq!(line.x_for_index(i), original.x_for_index(i));
        }
    });
}

thread_local! {
    static HOST: Cell<bool> = const { Cell::new(false) };
}

// Independent Chrome 161 measurements at 16 CSS px on macOS. Leave the
// provider off for the rest of the suite, including other Web font tests.
pub(super) fn advance(text: &str, font: &TextFont, size: f32) -> Option<f32> {
    if !HOST.get() || size != 16.0 || font.weight != 400.0 || font.italic {
        return None;
    }
    match text {
        "Search" => Some(50.515625),
        "Retry" => Some(38.46875),
        _ => None,
    }
}

fn with_web_fonts(test: impl FnOnce(&WindowTextSystem)) {
    with_system(false, |system| test(&system));
}

fn with_system(host: bool, test: impl FnOnce(Rc<WindowTextSystem>)) {
    struct Restore(bool, bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            crate::installed_fonts::WEB_TEST.set(self.0);
            HOST.set(self.1);
        }
    }
    let _restore = Restore(
        crate::installed_fonts::WEB_TEST.replace(true),
        HOST.replace(host),
    );
    let platform =
        Arc::new(gpui_renderer_wgpu::CosmicTextSystem::new_without_system_fonts("IBM Plex Sans"));
    platform
        .add_fonts(
            crate::web_faces()
                .map(Cow::Borrowed)
                .into_iter()
                .chain([Cow::Borrowed(
                    &include_bytes!("../../../fonts/DroidSansFallback.ttf")[..],
                )])
                .collect(),
        )
        .expect("bundled faces");
    crate::text_shadow::install_for_layout(platform.clone());
    let system = WindowTextSystem::new(Arc::new(TextSystem::new(platform)));
    test(Rc::new(system));
}

#[test]
fn web_fraction_uses_the_selected_bundled_faces_underline() {
    with_web_fonts(|system| {
        let mut style = style("Arial, sans-serif");
        style.font.size = 54.0;
        let (runs, _) = select_runs(system, "x", &style, true);
        assert_eq!(runs[0].font.family, WEB_FALLBACK);
        let constants = super::super::formula_text::constants(system, &style, true)
            .expect("bundled formula metrics");
        let face = ttf_parser::Face::parse(crate::web_faces()[0], 0).expect("regular face");
        let underline = face.underline_metrics().expect("post underline");
        let expected = f64::from(underline.thickness) * 54.0 / f64::from(face.units_per_em());
        assert!(expected > 0.0);
        assert!(!constants.from_table);
        assert_eq!(constants.fraction_rule_thickness, expected);
    });
}

fn style(family: &str) -> TextStyle {
    TextStyle {
        font: TextFont {
            family: family.into(),
            size: 16.0,
            weight: 400.0,
            ..Default::default()
        },
        ..Default::default()
    }
}

#[test]
fn an_explicit_axis_or_nonstandard_matching_axis_is_not_a_plain_css_font() {
    use dui_core::source_model::{FontVariationAxis, FontVariationAxisOrigin as Origin};
    let mut font = style("system-ui").font;
    for (tag, value, origin, accepted) in [
        ("wght", 400.0, Origin::FontMatching, true),
        ("wght", 400.0, Origin::Explicit, false),
        ("wght", 700.0, Origin::FontMatching, false),
        ("wdth", 90.0, Origin::FontMatching, false),
        ("opsz", 16.0, Origin::OpticalSizing, true),
        ("opsz", 12.0, Origin::OpticalSizing, false),
        ("opsz", 16.0, Origin::Explicit, false),
        ("ital", 1.0, Origin::FontMatching, false),
        ("GRAD", 0.0, Origin::Explicit, false),
    ] {
        font.variation_axes = vec![FontVariationAxis {
            tag: tag.into(),
            value,
            origin,
        }];
        assert_eq!(plain(&font), accepted, "{tag} {origin:?} {value}");
    }
}

#[test]
fn an_explicit_face_or_an_earlier_generic_keeps_its_advance() {
    with_web_fonts(|system| {
        for stack in [
            "Roboto, system-ui",
            "'Roboto', system-ui",
            "sans-serif, system-ui",
            "serif, system-ui",
            "\"system-ui\"",
            "unknown",
            "-apple-system",
            "",
        ] {
            let (_, _, used) = shape(system, "ABC", (&style(stack), 1.0), true, None);
            assert_eq!(used, Substitution::None, "{stack}");
        }
        for stack in [
            "system-ui, Roboto",
            "missing, SYSTEM-UI",
            "ui-sans-serif, system-ui",
        ] {
            let (_, _, used) = shape(system, "ABC", (&style(stack), 1.0), true, None);
            assert_eq!(used, Substitution::PackagedAdvance, "{stack}");
        }
        let (_, _, native) = shape(system, "ABC", (&style("system-ui"), 1.0), false, None);
        assert_eq!(native, Substitution::None);
        let (_, _, cjk) = shape(system, "水", (&style("system-ui"), 1.0), true, None);
        assert_eq!(cjk, Substitution::None);
    });
}

#[test]
fn a_measured_keyword_can_change_the_break_without_changing_the_packaged_face() {
    with_web_fonts(|system| {
        let request = style("system-ui");
        let mut sum = 0.0;
        let mut packaged = 0.0;
        // Chrome 161 on macOS, the two 16px catalog labels. Each button
        // adds 32px of padding and an 8px margin. The content width is 167px.
        for (text, width) in [("Search", 50.515625), ("Retry", 38.46875)] {
            let (runs, ranges) = select_runs(system, text, &request, true);
            let id = system.resolve_font(&runs[0].font);
            let mut line = web_line::shape(system, text, 16.0, &runs);
            let original = line.clone();
            assert_eq!(
                apply(&mut line, &ranges.keyword, id, &request.font, |_| Some(
                    width
                )),
                Substitution::HostAdvance
            );
            assert_eq!(line.width, px(width));
            let (_, named, used) = shape(system, text, (&style("Roboto"), 1.0), true, None);
            assert_eq!(named.width, original.width);
            assert_eq!(used, Substitution::None);
            assert_eq!(line.runs[0].font_id, original.runs[0].font_id);
            sum += f32::from(line.width) + 40.0;
            packaged += f32::from(original.width) + 40.0;
        }
        assert!(packaged <= 167.0 && sum > 167.0, "{packaged} vs {sum}");
    });
}

#[test]
fn missing_or_mixed_measurements_keep_the_shaped_width_and_one_reason() {
    with_web_fonts(|system| {
        let request = style("system-ui");
        let (runs, ranges) = select_runs(system, "Ab", &request, true);
        let id = system.resolve_font(&runs[0].font);
        let mut line = web_line::shape(system, "Ab", 16.0, &runs);
        let before = line.width;
        let mut report = crate::RenderReport::default();
        for value in [
            None,
            Some(0.),
            Some(-1.),
            Some(f32::NAN),
            Some(f32::INFINITY),
        ] {
            let reason = apply(&mut line, &ranges.keyword, id, &request.font, |_| value);
            assert_eq!(reason, Substitution::PackagedAdvance);
            reason.report(&mut report);
        }
        assert_eq!(report.unrenderable.len(), 1);
        assert_eq!(report.unrenderable[0].property, "fontFamily");
        assert_eq!(report.unrenderable[0].text, "system-ui");
        assert!(report.unrenderable[0].reason.contains("Roboto"));
        let partial = 1..2;
        assert_eq!(
            apply(
                &mut line,
                std::slice::from_ref(&partial),
                id,
                &request.font,
                |part| {
                    assert_eq!(part, "b");
                    None
                }
            ),
            Substitution::PackagedAdvance
        );
        let mut styled = request.font.clone();
        styled.variant_numeric = Some("tabular-nums".into());
        assert_eq!(
            apply(&mut line, &ranges.keyword, id, &styled, |_| panic!(
                "numeric feature"
            )),
            Substitution::PackagedAdvance
        );
        assert_eq!(
            apply(
                &mut line,
                &ranges.keyword,
                gpui::FontId(usize::MAX),
                &request.font,
                |_| panic!("fallback")
            ),
            Substitution::None
        );
        assert_eq!(line.width, before);
    });
}

/// The painter gives the size on the card. The host spaces a small text of its own wider, so
/// it has to be asked for the size of the page.
#[test]
fn a_zoomed_line_keeps_the_places_of_its_glyphs() {
    use dui_core::source_model::{FontVariationAxis, FontVariationAxisOrigin as Origin};
    with_system(true, |system| {
        let mut page = style("system-ui");
        page.font.variation_axes = vec![FontVariationAxis {
            tag: "opsz".into(),
            value: 16.0,
            origin: Origin::OpticalSizing,
        }];
        let line_at = |style: &TextStyle, zoom: f32| {
            let mut style = style.clone();
            style.font.size *= f64::from(zoom);
            shape(&system, "Search", (&style, zoom), true, None)
        };
        let near = |one: gpui::Pixels, other: gpui::Pixels| f32::from(one - other).abs() < 1e-3;
        for zoom in [0.25, 0.61, 0.74, 0.89, 1.0, 1.5] {
            let (_, line, used) = line_at(&page, zoom);
            assert_eq!(used, Substitution::HostAdvance, "{zoom}");
            assert!(near(line.width, px(50.515625 * zoom)), "{zoom}: {line:?}");
            assert!(near(line.font_size, px(16.0 * zoom)), "{zoom}: {line:?}");
            let (_, whole, _) = line_at(&page, 1.0);
            assert!(near(line.ascent, whole.ascent * zoom), "{zoom}: {line:?}");
            for at in 0..6 {
                let place = whole.x_for_index(at) * zoom;
                assert!(near(line.x_for_index(at), place), "{zoom}: {line:?}");
            }
            // Another font is shaped at the size on the card, as before.
            let named = style("Roboto");
            let (runs, line, _) = line_at(&named, zoom);
            let mut painted = named.clone();
            painted.font.size *= f64::from(zoom);
            let size = text_font::glyph_size(&painted, true);
            let plain = web_line::shape(&system, "Search", size, &runs);
            assert_eq!(line.width, plain.width, "{zoom}");
            for at in 0..6 {
                assert_eq!(line.x_for_index(at), plain.x_for_index(at), "{zoom}");
            }
        }
    });
}
