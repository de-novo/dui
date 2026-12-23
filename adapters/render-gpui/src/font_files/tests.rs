use super::*;

pub(crate) fn fixture(name: &str) -> Vec<u8> {
    let path = format!(
        "{}/fixtures/page-fonts/fonts/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read(&path).unwrap_or_else(|error| panic!("{path}: {error}"))
}

fn family_of(bytes: &[u8]) -> Option<String> {
    let face = ttf_parser::Face::parse(bytes, 0).ok()?;
    face.names()
        .into_iter()
        .find(|name| name.name_id == ttf_parser::name_id::FAMILY && name.is_unicode())
        .and_then(|name| name.to_string())
}

#[test]
fn every_container_becomes_a_face_under_its_own_name() {
    let mut families = std::collections::BTreeSet::new();
    for file in [
        "DuiTestSans-Regular.woff2",
        "DuiTestSans-Bold.ttf",
        "DuiTestCff.otf",
        "DuiTestPair.ttc",
        "DuiTestVar.ttf",
        "DuiTestColor-COLRv1.ttf",
    ] {
        let prepared = prepare(
            &decode(&fixture(file), Origin::Download).expect(file),
            &FaceChanges::default(),
        )
        .expect(file);
        assert_eq!(
            family_of(&prepared.bytes).as_deref(),
            Some(prepared.family.as_str())
        );
        families.insert(prepared.family);
    }
    assert_eq!(families.len(), 6, "{families:?}");
}

#[test]
fn the_same_bytes_unwrap_to_the_same_outlines() {
    // WOFF and WOFF2 carry the TrueType file they were made from.
    let advance = |file: &str| {
        let prepared = prepare(
            &decode(&fixture(file), Origin::Download).expect(file),
            &FaceChanges::default(),
        )
        .expect(file);
        let face = ttf_parser::Face::parse(&prepared.bytes, 0).expect("face");
        let glyph = face.glyph_index('M').expect("M");
        (face.glyph_hor_advance(glyph), face.units_per_em())
    };
    let plain = advance("DuiTestSans-Regular.ttf");
    assert_eq!(advance("DuiTestSans-Regular.woff"), plain);
    assert_eq!(advance("DuiTestSans-Regular.woff2"), plain);
}

#[test]
fn a_collection_gives_its_first_face() {
    let prepared = prepare(
        &decode(&fixture("DuiTestPair.ttc"), Origin::Download).expect("ttc"),
        &FaceChanges::default(),
    )
    .expect("ttc");
    let face = ttf_parser::Face::parse(&prepared.bytes, 0).expect("face");
    // The first face of the pair is the tall one.
    assert_eq!(face.ascender(), 950);
}

#[test]
fn broken_and_foreign_bytes_say_why() {
    let broken = decode(&fixture("DuiTestBroken.woff2"), Origin::Download);
    assert!(broken.is_err_and(|reason| reason.contains("WOFF2")));
    let html = decode(b"<!doctype html>", Origin::Download);
    assert!(html.is_err_and(|reason| reason.contains("not a font")));
}

#[test]
fn metric_descriptors_are_written_into_the_face() {
    let changes = FaceChanges {
        metrics: Metrics {
            size_adjust: Some(2.0),
            ascent: Some(0.5),
            descent: Some(0.25),
            line_gap: None,
        },
        ..FaceChanges::default()
    };
    let face = decode(&fixture("DuiTestTall.ttf"), Origin::Download).expect("tall");
    let prepared = prepare(&face, &changes).expect("tall");
    let face = ttf_parser::Face::parse(&prepared.bytes, 0).expect("face");
    // Twice the size: the overrides are parts of the doubled size, so of the original em.
    assert_eq!(face.units_per_em(), 500);
    assert_eq!((face.ascender(), face.descender()), (500, -250));
    // The line gap keeps its font units, now worth twice as much.
    assert_eq!(face.line_gap(), 250);
}

#[test]
fn a_variable_font_gives_one_face_of_its_family_for_each_weight() {
    let file = fixture("DuiTestVar.ttf");
    let faces = weight_faces(&file).expect("faces").expect("a weight axis");
    let weights: Vec<u16> = faces
        .iter()
        .map(|bytes| {
            assert_eq!(family_of(bytes), family_of(&file));
            let face = ttf_parser::Face::parse(bytes, 0).expect("face");
            assert!(!face.is_variable());
            face.weight().to_number()
        })
        .collect();
    assert!(weights.len() > 1 && weights.is_sorted(), "{weights:?}");
    assert_eq!(weight_faces(&fixture("DuiTestSans-Bold.ttf")), Ok(None));
}
