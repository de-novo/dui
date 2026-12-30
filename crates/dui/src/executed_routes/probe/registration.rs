//! Keep module paths in Rust. The project host collates only source labels.
use super::inputs::Registration;
use serde_json::Value;

pub(super) fn labels(registrations: &[Registration]) -> Vec<&str> {
    registrations
        .iter()
        .map(|file| file.relative.as_str())
        .collect()
}

pub(super) fn entry(
    config: &Value,
    registrations: &[Registration],
    order: &[usize],
) -> Result<String, String> {
    let imports = config["imports"]
        .as_str()
        .ok_or("route probe imports must be a string")?;
    let calls = config["calls"]
        .as_str()
        .ok_or("route probe calls must be a string")?;

    // Validate before expanding any path. Repeating one large record could
    // otherwise multiply the scanner's 8 MiB serialized registration budget.
    const INVALID: &str = "invalid route probe registration order";
    if order.len() != registrations.len() {
        return Err(INVALID.into());
    }
    let mut seen = vec![false; registrations.len()];
    for &index in order {
        if std::mem::replace(seen.get_mut(index).ok_or(INVALID)?, true) {
            return Err(INVALID.into());
        }
    }

    // The scanner already counts JSON escapes. Stream the same literals into
    // one buffer, adding only fixed binding text per module (at most 100,000).
    let mut source = imports.as_bytes().to_vec();
    for &index in order {
        let file = &registrations[index];
        // inputs::paths resolves dot segments before producing registrations.
        let specifier = file
            .absolute
            .to_str()
            .ok_or("route probe path is not UTF-8")?
            .replace('\\', "/");
        // A file that only runs elsewhere, such as a service worker, must not end the run.
        source.extend_from_slice(b"probe.registerModule(");
        serde_json::to_writer(&mut source, &file.relative).map_err(|error| error.to_string())?;
        source.extend_from_slice(b", await live.load(probe, ");
        serde_json::to_writer(&mut source, &file.relative).map_err(|error| error.to_string())?;
        source.extend_from_slice(b", () => import(");
        serde_json::to_writer(&mut source, &specifier).map_err(|error| error.to_string())?;
        source.extend_from_slice(b")));\n");
    }
    source.extend_from_slice(calls.as_bytes());
    String::from_utf8(source).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::{Registration, entry, labels};
    use serde_json::json;

    fn file(relative: &str, absolute: &str) -> Registration {
        Registration {
            relative: relative.into(),
            absolute: absolute.into(),
        }
    }

    #[test]
    fn discovery_requires_both_fragments_even_without_modules() {
        let config = json!({"imports":"start\n","calls":"end"});
        assert_eq!(entry(&config, &[], &[]).as_deref(), Ok("start\nend"));
        for invalid in [
            json!({"imports":""}),
            json!({"calls":""}),
            json!({"imports":false,"calls":""}),
            json!({"imports":"","calls":[]}),
        ] {
            assert!(entry(&invalid, &[], &[]).is_err());
        }
    }

    #[test]
    fn rejects_incomplete_duplicate_extra_and_out_of_range_indices() {
        let files = [file("a", "/a"), file("b", "/b")];
        let config = json!({"imports":"","calls":""});
        for order in [&[0][..], &[1, 1], &[0, 1, 0], &[0, 2], &[usize::MAX, 1]] {
            assert!(entry(&config, &files, order).is_err());
        }
    }

    #[test]
    fn preserves_host_order_and_source_labels_for_collation_ties() {
        let files = [
            file("é.js", "/src/first.js"),
            file("e\u{301}.js", "/src/second.js"),
            file("a.js", r"C:\src\a.js"),
        ];
        assert_eq!(labels(&files), ["é.js", "e\u{301}.js", "a.js"]);
        let config = json!({"imports":"import * as probe from './route-bindings.mjs';\n","calls":"run();\n"});
        assert_eq!(
            entry(&config, &files, &[2, 0, 1]).as_deref(),
            Ok(concat!(
                "import * as probe from './route-bindings.mjs';\n",
                "probe.registerModule(\"a.js\", await live.load(probe, \"a.js\", () => import(\"C:/src/a.js\")));\n",
                "probe.registerModule(\"é.js\", await live.load(probe, \"é.js\", () => import(\"/src/first.js\")));\n",
                "probe.registerModule(\"e\u{301}.js\", await live.load(probe, \"e\u{301}.js\", () => import(\"/src/second.js\")));\n",
                "run();\n"
            ))
        );
    }

    #[test]
    fn quotes_both_literals_without_interpreting_filename_text() {
        let files = [file("a\"\n\\.js", "/src/\"\t${x}.js")];
        let config = json!({"imports":"","calls":""});
        assert_eq!(
            entry(&config, &files, &[0]).as_deref(),
            Ok(concat!(
                r#"probe.registerModule("a\"\n\\.js", await live.load(probe, "a\"\n\\.js", () => import("/src/\"\t${x}.js")));"#,
                "\n"
            ))
        );
    }
}
