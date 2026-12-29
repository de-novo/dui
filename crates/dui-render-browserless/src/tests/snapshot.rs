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
