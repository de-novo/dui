//! The framed pipe that answers live layout requests.

use crate::{
    BrowserlessRenderer,
    budget::ProcessBudget,
    process::run_bounded_process,
    snapshot::{LAYOUT_LIMIT, answer_worker, decode_snapshot, snapshot_exchange},
};
use serde_json::Value;
use std::{
    process::{Command, Stdio},
    time::Duration,
};

#[test]
fn the_fourteenth_label_is_not_a_fourteenth_page() {
    // A control with ordinary compact page requests keeps the existing cap.
    for (labels, total, accepted) in [(false, 14, 13), (true, 13, 13), (true, 14, 14)] {
        let mut input = Vec::new();
        for i in 0..total {
            let mut frame = serde_json::json!({
                "rectangle": true,
                "targets": ["/html[1]/body[1]/span[1]"],
                "probeTexts": [format!("tick-{i}")],
                "settledUrl": "https://dui.local/"
            });
            if labels && i > 0 {
                frame["sameTextPage"] = Value::from("held");
            } else {
                frame["textPage"] = Value::from(format!("page-{i}"));
                if labels {
                    frame["textPage"] = Value::from("held");
                }
            }
            let payload = serde_json::to_vec(&frame).expect("compact frame");
            assert!(payload.len() <= 4096);
            input.extend_from_slice(
                &u32::try_from(payload.len())
                    .expect("frame length")
                    .to_be_bytes(),
            );
            input.extend_from_slice(&payload);
        }
        let completion = br#"{"settled":true}"#;
        input.extend_from_slice(completion);
        let mut rest = input.as_slice();
        let mut count = 0;
        let mut replies = Vec::new();
        let result = answer_worker(&mut rest, &mut replies, &mut |request| {
            assert_eq!(request["probeTexts"][0], format!("tick-{count}"));
            count += 1;
            Some(serde_json::json!({}))
        });
        assert!(rest.is_empty());
        assert_eq!(
            (count, result.refused),
            (accepted, (!labels).then_some(LAYOUT_LIMIT)),
            "labels={labels} total={total}"
        );
        assert_eq!(replies, b"\0\0\0\x02{}".repeat(accepted));
        if labels {
            assert_eq!(result.output, completion);
        } else {
            assert!(result.output.is_empty());
        }
    }
}

#[test]
fn compressed_snapshot_rejects_corruption_and_excess_decoded_data() {
    use miniz_oxide::deflate::compress_to_vec_zlib;
    let mut bytes = b"{}".to_vec();
    bytes.resize(8 * 1_048_576, b' ');
    let frame = |raw: &[u8]| {
        let mut frame = vec![0];
        frame.extend(compress_to_vec_zlib(raw, 1));
        frame
    };
    assert_eq!(decode_snapshot(&frame(&bytes)), Some(serde_json::json!({})));
    bytes.push(b' ');
    assert!(decode_snapshot(&frame(&bytes)).is_none());
    let mut broken = frame(b"{}");
    broken.pop();
    assert!(decode_snapshot(&broken).is_none());
}

#[test]
fn resize_pipe_accepts_one_frame_and_preserves_the_completion_line() {
    let mut request = vec![0, 0, 0, 2];
    request.extend_from_slice(b"{}");
    let completion = br#"{"settled":true}"#;
    request.extend_from_slice(completion);
    let mut reply = Vec::new();
    let stdout = snapshot_exchange(request.as_slice(), &mut reply, &mut |doc| {
        assert_eq!(doc, &serde_json::json!({}));
        Some(serde_json::json!({"w":72}))
    })
    .expect("exchange");
    assert_eq!(reply, b"\0\0\0\x08{\"w\":72}");
    assert_eq!(stdout, completion);
    let stdout = snapshot_exchange(completion.as_slice(), Vec::new(), &mut |_| {
        panic!("an ordinary completion is not a layout request")
    })
    .expect("ordinary output");
    assert_eq!(stdout, completion);
}

#[test]
fn compact_rectangles_share_a_bounded_pipe_with_one_delivery() {
    let doc = br#"{"rectangle":true}"#;
    let frame = [&(doc.len() as u32).to_be_bytes()[..], doc].concat();
    let mut input = frame.repeat(12);
    input.extend_from_slice(b"\0\0\0\x02{}");
    let mut extra = input.clone();
    extra.extend_from_slice(&frame);
    for (mut data, valid) in [(input, true), (extra, false)] {
        data.extend_from_slice(br#"{"settled":true}"#);
        let mut reply = Vec::new();
        let result = snapshot_exchange(data.as_slice(), &mut reply, &mut |_| None);
        assert_eq!(result.is_ok(), valid);
        assert_eq!(reply.len(), 13 * 4);
    }
}

#[test]
fn snapshot_pipe_reserves_delivery_and_rejects_extra_frames() {
    let frame = b"\0\0\0\x02{}";
    let completion = br#"{"settled":true}"#;
    for count in [7, 8] {
        let mut input = frame.repeat(count);
        input.extend_from_slice(completion);
        let mut reply = Vec::new();
        let output = snapshot_exchange(input.as_slice(), &mut reply, &mut |_| None);
        assert_eq!(reply, [0; 7 * 4]);
        if count == 7 {
            assert_eq!(output.expect("completion"), completion);
        } else {
            assert!(output.is_err());
        }
    }
}

#[test]
fn resize_pipe_bounds_both_frames_and_rejects_incomplete_input() {
    for input in [&[0, 16, 0, 1][..], &[0, 0, 0, 2, b'{']] {
        assert!(
            snapshot_exchange(input, Vec::new(), &mut |_| {
                panic!("oversized or truncated request")
            })
            .is_err()
        );
    }
    for input in [&b"\0\0\0\x02{}"[..], b"\0\0\0\x02xx"] {
        let mut reply = Vec::new();
        snapshot_exchange(input, &mut reply, &mut |_| {
            Some(Value::String("x".repeat(262_144)))
        })
        .expect("withhold reply");
        assert_eq!(reply, [0; 4]);
    }
}

#[test]
fn a_truncated_following_header_is_not_clean_end_of_input() {
    for tail in [&b"\0"[..], b"\0\0", b"\0\0\0"] {
        let message = [&b"\0\0\0\x02{}"[..], tail].concat();
        let mut reply = Vec::new();
        let result = snapshot_exchange(message.as_slice(), &mut reply, &mut |_| None);
        assert_eq!(reply, [0; 4]);
        assert_eq!(
            result.expect_err("partial header").kind(),
            std::io::ErrorKind::UnexpectedEof
        );
    }
}

#[test]
fn exact_request_and_reply_caps_work_in_short_reads_and_writes() {
    struct Bytes<T>(T);
    impl<T: std::io::Read> std::io::Read for Bytes<T> {
        fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
            let length = out.len().min(7);
            self.0.read(&mut out[..length])
        }
    }
    impl<T: std::io::Write> std::io::Write for Bytes<T> {
        fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
            self.0.write(&data[..data.len().min(3)])
        }
        fn flush(&mut self) -> std::io::Result<()> {
            self.0.flush()
        }
    }
    let mut request = 1_048_576u32.to_be_bytes().to_vec();
    request.extend_from_slice(b"{}");
    request.resize(4 + 1_048_576, b' ');
    request.extend_from_slice(br#"{"settled":true}"#);
    for length in [262_144, 262_145] {
        let mut reply = Vec::new();
        let output = snapshot_exchange(Bytes(request.as_slice()), Bytes(&mut reply), &mut |doc| {
            assert_eq!(doc, &serde_json::json!({}));
            Some(Value::String("x".repeat(length - 2)))
        })
        .expect("framed document");
        assert_eq!(output, br#"{"settled":true}"#);
        if length == 262_144 {
            assert_eq!(&reply[..4], &262_144u32.to_be_bytes());
            assert_eq!(reply.len(), length + 4);
            assert_eq!(
                serde_json::from_slice::<String>(&reply[4..])
                    .expect("reply")
                    .len(),
                length - 2
            );
        } else {
            assert_eq!(reply, [0; 4]);
        }
    }
}

#[test]
fn forty_chart_labels_keep_their_replies_and_completion() {
    let mut input = Vec::new();
    let mut expected = Vec::new();
    for index in 0..40 {
        let mut question = serde_json::json!({
            "rectangle": true,
            "targets": ["/html[1]/body[1]/span[1]"],
            "probeTexts": [format!("t{index}")],
            "settledUrl": "http://localhost/chart"
        });
        let key = if index == 0 {
            "textPage"
        } else {
            "sameTextPage"
        };
        question[key] = Value::from("page");
        let body = serde_json::to_vec(&question).expect("question");
        input.extend_from_slice(&(body.len() as u32).to_be_bytes());
        input.extend_from_slice(&body);
        let reply = format!(r#"{{"t{index}":{{"width":{index}}}}}"#);
        expected.extend_from_slice(&(reply.len() as u32).to_be_bytes());
        expected.extend_from_slice(reply.as_bytes());
    }
    let completion = br#"{"settled":true}"#;
    input.extend_from_slice(completion);
    let mut replies = Vec::new();
    let mut count = 0;
    let result = answer_worker(input.as_slice(), &mut replies, &mut |question| {
        let label = question["probeTexts"][0].as_str().expect("label");
        assert_eq!(label, format!("t{count}"));
        let answer = serde_json::json!({ (label): { "width": count } });
        count += 1;
        Some(answer)
    });
    assert_eq!(result.refused, None);
    assert_eq!(count, 40);
    assert_eq!(replies, expected);
    assert_eq!(result.output, completion);
}

#[test]
fn further_texts_have_a_limit_beside_the_one_of_pages() {
    let frame = |body: &str| {
        let length = u32::try_from(body.len()).expect("length");
        [&length.to_be_bytes()[..], body.as_bytes()].concat()
    };
    let text = |size: usize| {
        let body = r#"{"rectangle":true,"sameTextPage":"page"}"#;
        frame(&format!("{body:size$}"))
    };
    let page = frame(r#"{"rectangle":true}"#);
    let small = text(4_096);
    let large = text(4_097);
    let answered = |parts: &[(&[u8], usize)]| {
        let mut input: Vec<u8> = parts
            .iter()
            .flat_map(|(part, count)| part.repeat(*count))
            .collect();
        input.extend_from_slice(b"{}");
        let mut answers = 0;
        let exchanged = answer_worker(input.as_slice(), Vec::new(), &mut |_| {
            answers += 1;
            None
        });
        (answers, exchanged.refused)
    };
    assert_eq!(answered(&[(&page, 13), (&small, 256)]), (269, None));
    assert_eq!(answered(&[(&small, 257)]), (256, Some(LAYOUT_LIMIT)));
    assert_eq!(
        answered(&[(&small, 40), (&page, 14)]),
        (53, Some(LAYOUT_LIMIT))
    );
    assert_eq!(answered(&[(&large, 14)]), (13, Some(LAYOUT_LIMIT)));
}

#[test]
fn only_too_many_requests_are_named_as_the_layout_limit() {
    let line = br#"{"settled":true}"#;
    for (count, tail, refused) in [
        (7, &line[..], None),
        (8, &line[..], Some(LAYOUT_LIMIT)),
        (1, &b"\0\x10\0\x01"[..], None),
        (1, &b"\0\0"[..], None),
    ] {
        let input = [&b"\0\0\0\x02{}".repeat(count)[..], tail].concat();
        let mut rest = input.as_slice();
        let exchanged = answer_worker(&mut rest, Vec::new(), &mut |_| None);
        assert_eq!(exchanged.refused, refused, "{count} {tail:?}");
        assert_eq!(rest, [0; 0], "everything is read");
    }
}

/// A worker that sends `after` messages of a megabyte when it got no more answers.
fn over_the_limit(after: usize, last: &str, wall: Duration) -> Result<Value, String> {
    let script = format!(
        r#"
const {{ writeSync, readSync }} = require('node:fs');
const all = (buffer) => {{ for (let at = 0; at < buffer.length;) at += writeSync(1, buffer, at); }};
const send = (size) => {{
  const body = Buffer.alloc(size, ' '); body.write('{{}}');
  const length = Buffer.alloc(4); length.writeUInt32BE(size);
  all(length); all(body);
}};
let ends = 0;
for (let index = 0; index < 8; index += 1) {{ send(2); ends += readSync(0, Buffer.alloc(4)) === 0; }}
for (let index = 0; index < {after}; index += 1) {{
  send(1048576); ends += readSync(0, Buffer.alloc(4)) === 0;
}}
if (ends !== {after} + 1) process.exit(1);
{last}
"#
    );
    let node = BrowserlessRenderer::new().node().expect("node");
    let child = Command::new(node)
        .arg("-e")
        .arg(script)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("worker");
    let budget = ProcessBudget::cpu(Duration::from_secs(10)).with_wall_backstop(Some(wall));
    let mut answers = 0;
    let mut measure = |_: &Value| {
        answers += 1;
        None
    };
    let ended = run_bounded_process(child, budget, None, Some(&mut measure), &mut |_| {})
        .map_err(|error| error.to_string())?;
    assert!(ended.output.status.success());
    assert_eq!(answers, 7);
    Ok(serde_json::json!(ended.refused))
}

#[test]
fn a_worker_over_the_limit_ends_although_it_still_sends_large_requests() {
    let refused = over_the_limit(4, "", Duration::from_secs(30)).expect("the worker ends");
    assert_eq!(refused, LAYOUT_LIMIT);
}

#[test]
fn a_worker_over_the_limit_that_never_ends_says_so_at_its_deadline() {
    let last = "setInterval(() => {}, 1000);";
    let reason = over_the_limit(1, last, Duration::from_secs(3)).expect_err("a deadline");
    assert!(
        reason.starts_with("timeout-exceeded: wall-clock"),
        "{reason}"
    );
    assert!(reason.ends_with(", after layout-limit"), "{reason}");
}
