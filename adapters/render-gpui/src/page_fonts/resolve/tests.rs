use super::*;
use crate::font_files::tests::fixture;
use crate::page_fonts::plan::PlannedFace;
use dui_layout::font_matching::FaceRanges;

fn face(file: &str, weight: Option<&str>) -> (PageFace, Rc<FaceFile>) {
    let file =
        Rc::new(FaceFile::read(&fixture(file), crate::font_files::Origin::Download).expect("face"));
    let planned = PlannedFace {
        family: "T".to_owned(),
        ranges: FaceRanges::parse(weight, None, None, None).expect("ranges"),
        weight_declared: weight.is_some(),
        sources: Vec::new(),
        skipped: Vec::new(),
        skipped_gap: false,
        metrics: Default::default(),
        features: Vec::new(),
        variations: Vec::new(),
    };
    (
        PageFace {
            planned,
            file: Ok(file.clone()),
        },
        file,
    )
}

fn request(weight: f64, italic: bool, size: f64) -> Request {
    let font = TextFont {
        family: "T".to_owned(),
        size,
        weight,
        italic,
        ..Default::default()
    };
    Request::of(&font)
}

fn changes_of(rule: &PageFace, file: &Rc<FaceFile>, request: &Request) -> FaceChanges {
    changes(rule, file, request, Palette::default())
}

fn wght(changes: &FaceChanges) -> Option<f32> {
    changes
        .axes
        .iter()
        .find(|(tag, _)| tag == b"wght")
        .map(|(_, value)| *value)
}

#[test]
fn a_static_face_without_weight_is_faked_bold_from_600() {
    // Chrome 161: Regular without a descriptor is drawn bold at 700, not at 500.
    let (rule, file) = face("DuiTestSans-Regular.ttf", None);
    assert!(
        changes_of(&rule, &file, &request(700.0, false, 40.0))
            .shape
            .outset
            > 0.0
    );
    assert_eq!(
        changes_of(&rule, &file, &request(500.0, false, 40.0)).shape,
        Shape::default()
    );
}

#[test]
fn a_bold_descriptor_or_a_bold_font_is_not_faked() {
    // Chrome 161: Regular declared 700 and Bold declared 400 are both drawn as they are.
    let (rule, file) = face("DuiTestSans-Regular.ttf", Some("700"));
    assert_eq!(
        changes_of(&rule, &file, &request(700.0, false, 40.0))
            .shape
            .outset,
        0.0
    );
    let (rule, file) = face("DuiTestSans-Bold.ttf", Some("400"));
    assert_eq!(
        changes_of(&rule, &file, &request(700.0, false, 40.0))
            .shape
            .outset,
        0.0
    );
}

#[test]
fn a_variable_face_follows_the_weight_unless_a_descriptor_holds_it() {
    // Chrome 161: without a descriptor the axis takes the text's weight, even 400 against a
    // default of 100; a descriptor of 400 holds the axis there and fakes bold at 800.
    let (rule, file) = face("DuiTestVar.ttf", None);
    let free = changes_of(&rule, &file, &request(800.0, false, 40.0));
    assert_eq!((wght(&free), free.shape.outset), (Some(800.0), 0.0));
    assert_eq!(
        wght(&changes_of(&rule, &file, &request(400.0, false, 40.0))),
        Some(400.0)
    );
    let (rule, file) = face("DuiTestVar.ttf", Some("400"));
    let held = changes_of(&rule, &file, &request(800.0, false, 40.0));
    assert_eq!(wght(&held), Some(400.0));
    assert!(held.shape.outset > 0.0);
}

#[test]
fn italic_is_faked_only_for_an_upright_font() {
    let (rule, file) = face("DuiTestSans-Regular.ttf", None);
    assert_eq!(
        changes_of(&rule, &file, &request(400.0, true, 40.0))
            .shape
            .slant,
        SYNTHETIC_SLANT
    );
    let (rule, file) = face("DuiTestSans-Italic.ttf", None);
    assert_eq!(
        changes_of(&rule, &file, &request(400.0, true, 40.0))
            .shape
            .slant,
        0.0
    );
}

#[test]
fn a_face_declared_italic_is_not_slanted_once_more() {
    // Italic text in an upright file, measured in Chrome 159: a rule that says italic, or
    // oblique up to 14 degrees or more, keeps the file as it is. Every other rule slants it.
    let slant = |style: Option<&str>| {
        let (mut rule, file) = face("DuiTestSans-Regular.ttf", None);
        rule.planned.ranges = FaceRanges::parse(None, None, style, None).expect("ranges");
        changes_of(&rule, &file, &request(400.0, true, 40.0))
            .shape
            .slant
    };
    for style in ["italic", "oblique", "oblique 14deg", "oblique 0deg 14deg"] {
        assert_eq!(slant(Some(style)), 0.0, "{style}");
    }
    for style in ["normal", "oblique 13deg", "oblique 0deg 10deg"] {
        assert_eq!(slant(Some(style)), SYNTHETIC_SLANT, "{style}");
    }
    assert_eq!(slant(None), SYNTHETIC_SLANT);
}

#[test]
fn font_synthesis_none_keeps_the_face_as_it_is() {
    // Chrome 161 draws `font-synthesis: none` bold and italic text in the regular face.
    let (rule, file) = face("DuiTestSans-Regular.ttf", None);
    let mut request = request(700.0, true, 40.0);
    request.synthesis = dui_layout::FontSynthesis {
        weight: false,
        style: false,
    };
    assert_eq!(changes_of(&rule, &file, &request).shape, Shape::default());
}

#[test]
fn synthetic_bold_grows_with_the_size_as_in_chrome() {
    // Chrome 161 widens the 40px stem of the test font by about 0.6px on each side.
    assert!((synthetic_bold_outset(40.0) * 40.0 - 0.625).abs() < 1e-9);
    assert!((synthetic_bold_outset(9.0) - 1.0 / 48.0).abs() < 1e-12);
}

#[test]
fn prepared_for_text_requires_the_same_palette_and_every_character() {
    let alias = aliases::alias("example", 0);
    let mut font = TextFont {
        palette: Some("dark".into()),
        ..Default::default()
    };
    let key = Request::of(&font).key;
    CHOICES.with(|choices| {
        let mut choices = choices.borrow_mut();
        choices.insert(
            (alias.clone(), key.clone(), 'A'),
            Choice::Face {
                family: "prepared".into(),
                features: vec![],
            },
        );
        choices.insert(
            (alias.clone(), key, 'B'),
            Choice::Installed("fallback".into()),
        );
    });
    assert!(prepared_for_text(&alias, &font, "A"));
    assert!(!prepared_for_text(&alias, &font, "AB"));
    assert!(!prepared_for_text(&alias, &font, "AC"));
    assert!(!prepared_for_text(&alias, &font, ""));
    assert!(!prepared_for_text("installed", &font, "A"));
    font.palette = Some("light".into());
    assert!(!prepared_for_text(&alias, &font, "A"));
    forget();
}

#[test]
fn a_standalone_mark_in_another_face_does_not_prove_the_joined_run() {
    let alias = aliases::alias("segmented", 0);
    let font = TextFont {
        palette: Some("dark".into()),
        ..Default::default()
    };
    let key = Request::of(&font).key;
    let record = |ch, family: &str| {
        CHOICES.with(|choices| {
            choices.borrow_mut().insert(
                (alias.clone(), key.clone(), ch),
                Choice::Face {
                    family: family.into(),
                    features: vec![],
                },
            );
        });
    };
    record('A', "base");
    record('B', "second");
    assert!(prepared_for_text(&alias, &font, "AB"));
    for mark in ['\u{301}', '\u{fe0f}', '\u{200d}'] {
        let joined = format!("A{mark}B");
        assert!(!prepared_for_text(&alias, &font, &joined));
        record(mark, "second");
        assert!(!prepared_for_text(&alias, &font, &joined));
        record(mark, "base");
        assert!(prepared_for_text(&alias, &font, &joined));
    }
    forget();
}
