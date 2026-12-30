//! What the readers of Android files find, beside what no layout of the application shows.
use super::{F, File, layout, resources};
use serde_json::{Value as V, json};

const NS: &str = "xmlns:android=\"http://schemas.android.com/apk/res/android\"";

fn read(source: &str) -> V {
    layout("a.xml", source).expect("a layout").to_json()
}

fn place(source: &V) -> [f64; 4] {
    ["line", "column", "start", "end"].map(|key| source["location"][key].as_f64().expect(key))
}

#[test]
fn a_byte_order_mark_and_line_ends_keep_the_places_of_the_file() {
    let source = format!("\u{feff}<L {NS}\r\n\tandroid:alpha=\"1\">\r\n  <T/></L>");
    let found = read(&source);
    let from = &found[0]["facts"][0]["from"];
    assert_eq!(from["text"], "android:alpha=\"1\"");
    let [line, column, start, end] = place(from);
    assert_eq!([line, column], [2., 2.]);
    assert_eq!(&source[start as usize..end as usize], "android:alpha=\"1\"");
    assert_eq!(place(&found[1]["opening"])[..2], [3., 3.]);
    assert_eq!(found[1]["parent"], 0.0);
}

#[test]
fn entities_are_read_and_their_source_is_kept() {
    let found = read(&format!("<T {NS} android:text=\"é &amp; &#x1F600;\"/>"));
    assert_eq!(found[0]["literals"]["text"], "é & 😀");
    assert_eq!(
        found[0]["words"]["text"],
        "android:text=\"é &amp; &#x1F600;\""
    );
}

#[test]
fn a_namespace_counts_and_not_its_prefix() {
    let found = read(
        "<a:V xmlns:a=\"urn:x\" xmlns:q=\"http://schemas.android.com/apk/res/android\" \
         a:alpha=\"1\" q:alpha=\"0.5\"/>",
    );
    assert_eq!(found[0]["tag"], "urn:x V");
    assert_eq!(found[0]["attributes"], json!({"urn:x alpha": "1"}));
    assert_eq!(found[0]["facts"].as_array().map(Vec::len), Some(1));
    assert_eq!(found[0]["facts"][0]["value"], 0.5);
}

#[test]
fn markup_in_a_comment_or_in_character_data_is_no_element() {
    let found = read("<!-- <A/> --><L>x<!-- <B/> -->y<![CDATA[<C/>]]><T/></L>");
    let tags: Vec<_> = found.as_array().expect("elements").iter().collect();
    assert_eq!(tags.len(), 2);
    assert_eq!([&tags[0]["tag"], &tags[1]["tag"]], ["L", "T"]);
}

#[test]
fn a_file_that_is_not_well_formed_is_refused_with_its_name() {
    for source in [
        "",
        "<L>",
        "<L a=\"1\" a=\"2\"/>",
        "<L p:a=\"1\"/>",
        "<!DOCTYPE L><L/>",
    ] {
        let error = layout("a.xml", source).expect_err(source);
        assert!(error.starts_with("a.xml: "), "{error}");
        let files = [File {
            file: "values/a.xml".into(),
            text: source.into(),
        }];
        assert!(resources(&files).is_err(), "{source}");
    }
}

#[test]
fn a_resource_is_a_color_a_length_a_number_or_its_own_text() {
    let read = |raw| resources::literal(raw).to_json();
    assert_eq!(read("7dp"), json!({"value": 7, "unit": "dp"}));
    assert_eq!(read("#80112233"), json!([17.0, 34.0, 51.0, 128.0]));
    assert_eq!([read(" 0.5 "), read("0x10")], [0.5, 16.0]);
    for raw in ["#12345", "7in", "inf", "@color/other"] {
        assert_eq!(read(raw), raw);
    }
}

#[test]
fn a_comment_does_not_end_the_text_of_a_resource() {
    let table = resources(&[File {
        file: "values/a.xml".into(),
        text: "<resources><dimen name=\"a\">1<!-- one -->2dp</dimen><color name=\"b\">\
               <![CDATA[#123]]></color><eat-comment/></resources>"
            .into(),
    }]);
    let table = table.as_ref().map(F::to_json);
    let numbers = json!([17.0, 34.0, 51.0, 255.0]);
    assert_eq!(
        table,
        Ok(json!({"@dimen/a": {"value": 12, "unit": "dp"}, "@color/b": {"value": numbers}}))
    );
}
