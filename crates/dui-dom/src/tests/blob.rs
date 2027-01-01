//! `Blob` and `File`.
use super::*;

fn part(kind: u8, number: u32, bytes: &[u8]) -> Vec<u8> {
    [&[kind], &number.to_le_bytes()[..], bytes].concat()
}
fn made(parts: &[Vec<u8>], name: &str) -> u32 {
    let parts = Value::Bytes(parts.concat().into());
    if name.is_empty() {
        new("Blob", &[parts, Value::Undefined])
    } else {
        new("File", &[parts, name.into(), Value::Undefined])
    }
}
fn all(id: u32) -> Vec<u8> {
    match crate::blob::bytes(id) {
        Ok(Value::Bytes(all)) => all.to_vec(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_blob_joins_its_parts_and_a_file_is_one_too() {
    start("");
    let first = made(&[part(1, 2, b"ab")], "a.txt");
    assert_eq!(get(first, "name"), "a.txt".into());
    assert_eq!(get(first, "size"), Value::Number(2.0));
    let second = made(&[part(0, 2, &[0, 255]), part(2, first, b"")], "");
    assert_eq!(all(second), [0, 255, b'a', b'b']);
    assert_eq!(get(second, "type"), "".into());
    assert!(crate::blob::bytes(DOCUMENT).is_err());
    let date = member(first, "lastModified", "G", 3);
    assert!(members::invoke(date, second, &[]).is_err());
}
#[test]
fn a_slice_counts_from_the_end_and_never_leaves_its_blob() {
    start("");
    let blob = made(&[part(1, 6, b"abcdef")], "a");
    let nothing = || Value::Undefined;
    let cut = |id, from: Value, to: Value| {
        let made = call(id, "slice", &[from, to, "Text/PLAIN".into()]);
        made.expect("slice").object().expect("a blob")
    };
    let number = Value::Number;
    let middle = cut(blob, number(1.0), number(-1.0));
    assert_eq!(all(middle), b"bcde");
    assert_eq!(get(middle, "type"), "text/plain".into());
    assert_eq!(all(cut(middle, number(-2.0), nothing())), b"de");
    assert_eq!(all(cut(middle, number(1.5), number(9.0))), b"de");
    assert_eq!(all(cut(middle, number(f64::NAN), number(0.5))), b"");
    assert_eq!(all(cut(middle, number(3.0), number(1.0))), b"");
    assert_eq!(
        all(cut(middle, number(f64::NEG_INFINITY), nothing())),
        b"bcde"
    );
}
