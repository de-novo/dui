//! The framed pipe that answers live layout requests.

use crate::snapshot::{decode_snapshot, snapshot_exchange};
use serde_json::Value;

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
