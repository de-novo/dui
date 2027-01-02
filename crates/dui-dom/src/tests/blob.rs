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

#[test]
fn an_unselected_file_list_belongs_to_one_input() {
    start("<input id=a type=file><input id=b type=file><input id=c>");
    let input = query("#a");
    let files = get(input, "files");
    let list = files.object().expect("file list");
    assert_eq!(dom(|dom| dom.interface(list)), "FileList");
    assert_eq!(get(list, "length"), 0.0.into());
    assert_eq!(call(list, "item", &[0.0.into()]), Ok(Value::Null));
    assert!(dom(|dom| dom.reach(&[input])).objects.contains(&list));
    assert_eq!(get(input, "files"), files);
    assert_ne!(get(query("#b"), "files"), files);
    assert_eq!(get(query("#c"), "files"), Value::Null);
    set(input, "type", "text".into());
    assert_eq!(get(input, "files"), Value::Null);
    assert_eq!(get(list, "length"), 0.0.into());
    set(input, "type", "file".into());
    let again = get(input, "files");
    assert_ne!(again, files);
    assert_eq!(get(input, "files"), again);
    assert_eq!(get(again.object().expect("new list"), "length"), 0.0.into());
}

#[test]
fn a_file_list_follows_its_input_across_detachment() {
    start("<form><input type=file></form>");
    let form = query("form");
    let field = query("input");
    let files = get(field, "files");
    let pair = [field, files.object().expect("file list")];
    call(form, "removeChild", &[Value::Object(field)]).expect("detach");
    assert_eq!(left(&[field], &pair), pair);
    call(form, "appendChild", &[Value::Object(field)]).expect("reattach");
    assert_eq!(left(&[], &pair), pair);
    assert_eq!(get(field, "files"), files);
    set(field, "type", "text".into());
    set(field, "type", "file".into());
    assert_eq!(get(field, "files"), files);
    call(form, "removeChild", &[Value::Object(field)]).expect("detach");
    assert!(left(&[], &pair).is_empty());
}

#[test]
fn assigning_an_empty_list_does_not_keep_its_first_input_alive() {
    start("<input id=a type=file><input id=b type=file>");
    let a = query("#a");
    let b = query("#b");
    let files = get(a, "files");
    let list = files.object().expect("file list");
    let old = get(b, "files").object().expect("other list");
    set(b, "files", files.clone());
    set(b, "files", Value::Null);
    assert_eq!(get(b, "files"), files);
    let setter = member(b, "files", "G", 4);
    let error = members::invoke(setter, b, &[Value::Object(a)]).expect_err("not a FileList");
    assert!(error.starts_with("TypeError:"));
    call(query("body"), "removeChild", &[Value::Object(a)]).expect("detach");
    assert_eq!(left(&[], &[a, old, list]), [list]);
    assert_eq!(get(b, "files"), files);
    assert_eq!(get(list, "length"), 0.0.into());
    assert_eq!(call(list, "item", &[0.0.into()]), Ok(Value::Null));
}
