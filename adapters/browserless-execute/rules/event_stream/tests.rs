use super::*;
fn push(handle: u32, chunk: &str) -> String {
    utf16::write(chunk);
    dui_stream_push(handle);
    STREAMS.with_borrow(|s| String::from_utf16_lossy(&s.output))
}
#[test]
fn data_lines_and_empty_data() {
    let id = dui_stream_start();
    assert_eq!(
        push(id, "data: YHOO\ndata: +2\ndata: 10\n\n"),
        r#"[{"type":"message","data":"YHOO\u000a+2\u000a10","lastEventId":""}]"#
    );
    assert_eq!(
        push(id, "data\n\ndata\ndata\n\ndata:"),
        r#"[{"type":"message","data":"","lastEventId":""},{"type":"message","data":"\u000a","lastEventId":""}]"#
    );
}
#[test]
fn comments_empty_ids_and_one_leading_space() {
    let id = dui_stream_start();
    assert_eq!(
        push(
            id,
            ": test stream\n\ndata: first event\nid: 1\n\ndata:second event\nid\n\ndata:  third event\n\n"
        ),
        r#"[{"type":"message","data":"first event","lastEventId":"1"},{"type":"message","data":"second event","lastEventId":""},{"type":"message","data":" third event","lastEventId":""}]"#
    );
}
#[test]
fn custom_type_does_not_survive_a_blank_event() {
    assert_eq!(
        push(
            dui_stream_start(),
            "event: add\ndata: 7\n\nevent: idle\n\ndata: 8\n\n"
        ),
        r#"[{"type":"add","data":"7","lastEventId":""},{"type":"message","data":"8","lastEventId":""}]"#
    );
}
#[test]
fn all_chunk_boundaries_preserve_crlf_and_bom() {
    let input = "\u{feff}data: a\r\n\r\ndata: b\r\rdata: c\n\n";
    for i in 0..=input.len() {
        if !input.is_char_boundary(i) {
            continue;
        }
        let mut p = Parser::default();
        let mut actual = Vec::new();
        for part in [&input[..i], "", &input[i..]] {
            p.push(&part.encode_utf16().collect::<Vec<_>>(), |_, d, _| {
                actual.push(String::from_utf16_lossy(d))
            });
        }
        assert_eq!(actual, ["a", "b", "c"]);
    }
}
#[test]
fn reconnect_discards_partial_data_but_keeps_id_and_retry() {
    let a = dui_stream_start();
    let b = dui_stream_start();
    push(
        a,
        "\u{feff}retry: 50\nretry: 9s\nid: 4\ndata: x\n\nid: bad\0id\ndata: lost",
    );
    dui_stream_reset(a);
    assert_eq!(dui_stream_last_id(a), 1);
    assert_eq!(dui_stream_retry(a), 50.);
    assert_eq!(dui_stream_retry(b), -1.);
    assert_eq!(
        push(a, "data: y\n\n"),
        r#"[{"type":"message","data":"y","lastEventId":"4"}]"#
    );
    dui_stream_close(a);
    assert_eq!(push(a, "data: ignored\n\n"), "[]");
}
