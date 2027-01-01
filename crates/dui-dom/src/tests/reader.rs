//! `FileReader` and what it says of a read.
use super::*;

const LISTENER: u32 = 1400;
fn file() -> u32 {
    let parts = Value::Bytes([&[0, 2, 0, 0, 0][..], b"ab"].concat().into());
    new("Blob", &[parts, Value::Undefined])
}
fn reading(names: &[&str]) -> u32 {
    let reader = new("FileReader", &[]);
    for name in names {
        listen(reader, name, LISTENER, Value::Undefined);
    }
    reader
}
/// Runs what a read queued and answers what the page heard.
fn finish(tasks: usize) -> String {
    calls();
    for task in 0..tasks {
        window::run(task).expect("a task");
    }
    calls()
}
const ALL: [&str; 6] = ["loadstart", "progress", "load", "loadend", "abort", "error"];

#[test]
fn a_read_answers_after_its_tasks() {
    start("");
    let reader = reading(&ALL);
    call(reader, "readAsDataURL", &[Value::Object(file())]).expect("a read");
    assert_eq!(get(reader, "readyState"), Value::Number(1.0));
    assert_eq!(get(reader, "result"), Value::Null);
    let again = call(
        reader,
        "readAsText",
        &[Value::Object(file()), Value::Undefined],
    );
    assert!(again.is_err_and(|error| error.starts_with("InvalidStateError")));
    let heard = "1400:loadstart 1400:progress 1400:load 1400:loadend";
    assert_eq!(finish(3), heard);
    let url = "data:application/octet-stream;base64,YWI=";
    assert_eq!(get(reader, "result"), url.into());
    assert_eq!(get(reader, "readyState"), Value::Number(2.0));
}
#[test]
fn an_ended_read_stays_silent_and_keeps_nothing() {
    start("");
    let reader = reading(&[]);
    let blob = file();
    call(reader, "readAsBinaryString", &[Value::Object(blob)]).expect("a read");
    assert!(dom(|dom| dom.reach(&[reader])).objects.contains(&blob));
    call(reader, "abort", &[]).expect("an end");
    assert_eq!(finish(3), "");
    assert_eq!(get(reader, "result"), Value::Null);
    assert_eq!(get(reader, "readyState"), Value::Number(2.0));
    assert!(!dom(|dom| dom.reach(&[reader])).objects.contains(&blob));
    let page = call(
        reader,
        "readAsText",
        &[Value::Object(DOCUMENT), Value::Undefined],
    );
    assert!(page.is_err_and(|error| error.starts_with("TypeError")));
}
