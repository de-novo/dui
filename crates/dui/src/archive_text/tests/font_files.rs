//! Which of the files that a face names is the one its text is measured with.

use crate::archive_text::{
    ArchiveText,
    session::FontSession,
    test_support::{ascii_cmap, fixture, sfnt, woff},
};
use serde_json::json;
use sha2::{Digest, Sha256};

#[test]
fn measures_with_the_first_file_that_a_browser_tries() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("model.json");
    let (mut raw, style) = fixture(dir.path());
    let second = raw["documentStyle"]["fontFaces"][0]["sources"][0].clone();
    // Twice as wide as the second file.
    let data = woff(&sfnt(ascii_cmap(), 600));
    let sha = format!("{:x}", Sha256::digest(&data));
    let asset = format!("asset-{sha}.woff");
    std::fs::write(dir.path().join(&asset), &data).expect("write woff");
    let first = json!({"kind":"asset","path":"example.woff","format":"woff",
        "asset":asset,"sha256":sha,"bytes":data.len()});
    let with = |change: serde_json::Value| {
        let mut source = first.clone();
        source
            .as_object_mut()
            .expect("source")
            .extend(change.as_object().expect("change").clone());
        source
    };
    let mut width = |sources: serde_json::Value| {
        raw["documentStyle"]["fontFaces"][0]["sources"] = sources;
        let model = serde_json::from_value(raw.clone()).expect("model");
        ArchiveText::new(&model, &mut FontSession::new(&path))
            .local("aa", &style, None)
            .map(|measured| measured.width)
    };
    let narrow = width(json!([second])).expect("one file");
    assert_eq!(width(json!([first, second])), Ok(narrow * 2.0));
    assert_eq!(width(json!([second, first])), Ok(narrow));
    // Entries that no browser loads are passed over.
    for skipped in [
        json!({"format":"embedded-opentype"}),
        json!({"tech":["incremental"]}),
    ] {
        assert_eq!(width(json!([with(skipped), second])), Ok(narrow));
    }
    // A browser may find these, so the next file is no proof.
    for unknown in [
        json!({"kind":"local","name":"Example"}),
        json!({"kind":"unavailable","path":"example.woff"}),
        json!({"kind":"external","url":"https://assets.example.test/font.woff"}),
        with(json!({"bytes":1})),
    ] {
        assert_eq!(width(json!([unknown, second])), Err("unavailable-asset"));
    }
}
