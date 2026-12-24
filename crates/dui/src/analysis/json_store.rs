//! Owns how JSON files are written: compact, buffered and replaced as a whole.

use crate::failure;
use serde::Serialize;
use serde_json::Value;
use std::{
    fs,
    io::{self, BufWriter, Write},
    path::Path,
};

fn write_compact_json<W, T>(writer: W, data: &T) -> io::Result<()>
where
    W: Write,
    T: Serialize + ?Sized,
{
    let mut buffered = BufWriter::new(writer);
    serde_json::to_writer(&mut buffered, data).map_err(io::Error::from)?;
    buffered.flush()
}

fn store_with<F>(path: &Path, write: F) -> Result<(), (u8, Value)>
where
    F: FnOnce(&fs::File) -> io::Result<()>,
{
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let staged = tempfile::NamedTempFile::new_in(parent).map_err(|e| failure(3, &e.to_string()))?;
    write(staged.as_file()).map_err(|e| failure(3, &e.to_string()))?;
    staged
        .persist(path)
        .map_err(|e| failure(3, &e.to_string()))?;
    Ok(())
}

pub(crate) fn store_serialized<T: Serialize + ?Sized>(
    path: &Path,
    data: &T,
) -> Result<(), (u8, Value)> {
    store_with(path, |file| write_compact_json(file, data))
}

pub(crate) fn store(path: &Path, data: &Value) -> Result<(), (u8, Value)> {
    store_serialized(path, data)
}

#[cfg(test)]
mod tests {
    use super::{store, store_with, write_compact_json};
    use serde_json::{Value, json};
    use sha2::{Digest, Sha256};
    use std::{
        collections::BTreeSet,
        fs,
        io::{self, Write},
    };

    #[test]
    fn store_writes_compact_json_that_round_trips_for_large_payloads() {
        let dir = tempfile::tempdir().unwrap();
        let edges: Vec<Value> = (0..33)
            .flat_map(|from| {
                (0..33).map(move |to| {
                    json!({
                        "source": format!("route:/screen-{from}"),
                        "target": format!("route:/screen-{to}"),
                        "kind": "linksTo",
                        "modelEdge": format!("edge:{from}:{to}"),
                        "navigationKind": "link",
                        "origin": "explicit",
                        "location": {
                            "file": format!("src/screens/Screen{from}.tsx"),
                            "line": to + 10,
                            "column": 9
                        }
                    })
                })
            })
            .collect();
        let payload = json!({
            "nodes": (0..33)
                .map(|i| json!({
                    "id": format!("route:/screen-{i}"),
                    "kind": "screen",
                    "label": format!("/screen-{i}"),
                    "sourceModel": true
                }))
                .collect::<Vec<_>>(),
            "edges": edges,
            "sourceModel": "source-model.json"
        });

        let expected = serde_json::to_vec(&payload).unwrap();
        assert!(expected.len() > 64 * 1024);
        let expected_sha = Sha256::digest(&expected);

        let unbuffered_path = dir.path().join("unbuffered.json");
        let unbuffered_file = fs::File::create(&unbuffered_path).unwrap();
        serde_json::to_writer(&unbuffered_file, &payload).unwrap();
        let unbuffered_bytes = fs::read(&unbuffered_path).unwrap();
        assert_eq!(unbuffered_bytes, expected);

        let target = dir.path().join("graph.json");
        store(&target, &payload).unwrap();
        let stored_first = fs::read(&target).unwrap();
        assert_eq!(stored_first, expected);
        assert_eq!(
            serde_json::from_slice::<Value>(&stored_first).unwrap(),
            payload
        );
        assert_eq!(Sha256::digest(&stored_first), expected_sha);

        fs::write(&target, b"{\"stale\":true}").unwrap();
        store(&target, &payload).unwrap();
        let stored_overwrite = fs::read(&target).unwrap();
        assert_eq!(stored_overwrite, expected);
        assert_eq!(Sha256::digest(&stored_overwrite), expected_sha);

        let entries: BTreeSet<String> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            entries,
            BTreeSet::from(["graph.json".to_owned(), "unbuffered.json".to_owned()])
        );
    }

    #[test]
    fn write_compact_json_buffers_writes_and_handles_short_writes() {
        struct CountingWriter {
            bytes: Vec<u8>,
            write_calls: usize,
            flush_calls: usize,
            max_chunk: usize,
        }

        impl Write for CountingWriter {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                self.write_calls += 1;
                let n = buf.len().min(self.max_chunk);
                self.bytes.extend_from_slice(&buf[..n]);
                Ok(n)
            }

            fn flush(&mut self) -> io::Result<()> {
                self.flush_calls += 1;
                Ok(())
            }
        }

        let payload = json!({
            "items": (0..400)
                .map(|i| json!({"id": i, "route": format!("/screen-{i}"), "ok": true}))
                .collect::<Vec<_>>()
        });
        let expected = serde_json::to_vec(&payload).unwrap();

        let mut unbuffered = CountingWriter {
            bytes: Vec::new(),
            write_calls: 0,
            flush_calls: 0,
            max_chunk: usize::MAX,
        };
        serde_json::to_writer(&mut unbuffered, &payload).unwrap();
        assert_eq!(unbuffered.bytes, expected);

        let mut buffered = CountingWriter {
            bytes: Vec::new(),
            write_calls: 0,
            flush_calls: 0,
            max_chunk: usize::MAX,
        };
        write_compact_json(&mut buffered, &payload).unwrap();
        assert_eq!(buffered.bytes, expected);
        assert_eq!(buffered.flush_calls, 1);
        assert!(
            buffered.write_calls * 50 < unbuffered.write_calls,
            "buffered writes ({}) should be far fewer than unbuffered writes ({})",
            buffered.write_calls,
            unbuffered.write_calls
        );

        let mut short_writer = CountingWriter {
            bytes: Vec::new(),
            write_calls: 0,
            flush_calls: 0,
            max_chunk: 17,
        };
        write_compact_json(&mut short_writer, &payload).unwrap();
        assert_eq!(short_writer.bytes, expected);
        assert_eq!(short_writer.flush_calls, 1);
    }

    #[test]
    fn write_compact_json_propagates_flush_and_partial_write_errors() {
        struct FailOnWrite {
            remaining: usize,
            zero_after_budget: bool,
        }

        impl Write for FailOnWrite {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                if self.remaining == 0 {
                    return if self.zero_after_budget {
                        Ok(0)
                    } else {
                        Err(io::Error::other("disk full during flush"))
                    };
                }
                let n = buf.len().min(self.remaining);
                self.remaining -= n;
                Ok(n)
            }

            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }

        struct FailOnInnerFlush(Vec<u8>);

        impl Write for FailOnInnerFlush {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                self.0.extend_from_slice(buf);
                Ok(buf.len())
            }

            fn flush(&mut self) -> io::Result<()> {
                Err(io::Error::other("inner flush error"))
            }
        }

        let small = json!({"screen": "/home", "ok": true});
        let err = write_compact_json(
            FailOnWrite {
                remaining: 0,
                zero_after_budget: false,
            },
            &small,
        )
        .unwrap_err();
        assert!(
            err.to_string().contains("disk full during flush"),
            "unexpected error: {err}"
        );

        let err = write_compact_json(FailOnInnerFlush(Vec::new()), &small).unwrap_err();
        assert!(
            err.to_string().contains("inner flush error"),
            "unexpected error: {err}"
        );

        let large = json!({
            "edges": (0..600).map(|i| json!({"from": i, "to": i + 1})).collect::<Vec<_>>()
        });
        let err = write_compact_json(
            FailOnWrite {
                remaining: 4096,
                zero_after_budget: true,
            },
            &large,
        )
        .unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::WriteZero);
    }

    #[test]
    fn store_preserves_existing_file_and_cleans_up_temp_file_on_error() {
        let dir = tempfile::tempdir().unwrap();
        let existing = dir.path().join("graph.json");
        let original = b"{\"preserved\":true}";
        fs::write(&existing, original).unwrap();

        let (code, body) = store_with(&existing, |mut file| {
            file.write_all(b"{\"partial\":")?;
            Err(io::Error::other("simulated flush failure"))
        })
        .unwrap_err();
        assert_eq!(code, 3);
        assert!(
            body.to_string().contains("simulated flush failure"),
            "unexpected error payload: {body}"
        );
        assert_eq!(fs::read(&existing).unwrap(), original);

        let absent = dir.path().join("report.json");
        let (code, _) = store_with(&absent, |mut file| {
            file.write_all(b"{\"truncated\":")?;
            Err(io::Error::other("simulated write failure"))
        })
        .unwrap_err();
        assert_eq!(code, 3);
        assert!(!absent.exists());

        let as_dir = dir.path().join("target-dir");
        fs::create_dir(&as_dir).unwrap();
        let (code, _) = store(&as_dir, &json!({"ok": true})).unwrap_err();
        assert_eq!(code, 3);
        assert!(as_dir.is_dir());

        let entries: BTreeSet<String> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            entries,
            BTreeSet::from(["graph.json".to_owned(), "target-dir".to_owned()])
        );
    }
}
