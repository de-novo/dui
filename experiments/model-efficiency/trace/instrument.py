"""Instrument the pinned scratch checkout's existing send_json without changing its payload."""
from pathlib import Path
import sys

path = Path(sys.argv[1]) / 'crates/dui/src/viewer.rs'
code = path.read_text()
needle = '    let bytes = serde_json::to_vec(body).unwrap_or_else(|_| b"{}".to_vec());'
marker = '''    let measure = body.get("kind").and_then(Value::as_str) == Some("patch")
        && std::env::var_os("DUI_HOT_TIMING").is_some();
    let clock = std::time::Instant::now();
'''
assert code.count(needle) == 1 and marker not in code
path.write_text(code.replace(needle, marker + needle + '''
    let encode_ms = clock.elapsed().as_secs_f64() * 1000.;
    if measure {
        eprintln!("{}", serde_json::json!({
            "kind":"trace-wire", "revision":body["revision"], "encodeMs":encode_ms,
            "wireBytes":bytes.len(), "baseRevision":body["patch"]["baseRevision"],
        }));
    }'''))
