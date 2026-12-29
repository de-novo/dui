//! The scan port supports TS6 and TS7. Keep source text and identifier
//! positions from the same official snapshot, even for unsaved compiler input.
use super::*;
use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader, Write},
    process::{ChildStdin, ChildStdout, Stdio},
};

struct Host {
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    flags: Value,
    optional: u64,
}

fn error(e: impl std::fmt::Display) -> (u8, Value) {
    failure(3, &e.to_string())
}

fn receive(stdout: &mut impl BufRead) -> Reply {
    let mut line = String::new();
    stdout.read_line(&mut line).map_err(error)?;
    serde_json::from_str(&line).map_err(error)
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn targets(text: &str, starts: &[Value], queries: &[Value]) -> Vec<Option<usize>> {
    let mut positions = BTreeMap::new();
    for (i, start) in starts.iter().enumerate() {
        if let Some(start) = start.as_u64() {
            positions.entry(start as usize).or_insert(i);
        }
    }
    let mut offsets: Vec<_> = queries
        .iter()
        .map(|row| row["start"].as_f64().unwrap_or_default() as usize)
        .collect();
    offsets.sort_unstable();
    offsets.dedup();
    let mut converted = BTreeMap::new();
    let (mut byte, mut units) = (0, 0);
    for offset in offsets {
        let boundary = text.floor_char_boundary(offset.min(text.len()));
        units += text[byte..boundary].encode_utf16().count();
        byte = boundary;
        converted.insert(offset, units);
    }
    // Duplicate IDs bind to the first visited matching identifier in that file.
    let mut first = BTreeMap::new();
    for row in queries {
        let offset = row["start"].as_f64().unwrap_or_default() as usize;
        if let Some(index) = positions.get(&converted[&offset]) {
            let id = row["id"].as_str().unwrap_or_default();
            let target = first.entry(id).or_insert(*index);
            *target = (*target).min(*index);
        }
    }
    queries
        .iter()
        .map(|row| first.get(row["id"].as_str().unwrap_or_default()).copied())
        .collect()
}

impl Host {
    fn exchange(&mut self, request: Value) -> Reply {
        writeln!(self.stdin, "{request}").map_err(error)?;
        self.stdin.flush().map_err(error)?;
        receive(&mut self.stdout)
    }
    fn call(&mut self, op: &str, ty: &Value) -> Reply {
        let mut frame = self.exchange(json!({"op":op,"ref":ty["ref"]}))?;
        if let Some(reason) = frame["error"].as_str() {
            return Err(error(reason));
        }
        Ok(frame["value"].take())
    }
    fn describe(&mut self, ty: &Value, depth: u8) -> Reply {
        if depth > 6 || ty.is_null() {
            return Ok(json!({"kind":"unknown"}));
        }
        let flags = ty["flags"].as_u64().unwrap_or_default();
        let has = |name: &str| flags & self.flags[name].as_u64().unwrap_or_default() != 0;
        if has("Union") {
            let mut members = Vec::new();
            for member in list(&self.call("union", ty)?) {
                members.push(self.describe(member, depth + 1)?);
            }
            return Ok(json!({"kind":"union","members":members}));
        }
        for (flag, text) in [
            ("Any", "any"),
            ("Unknown", "unknown"),
            ("Undefined", "undefined"),
        ] {
            if has(flag) {
                return Ok(json!({"kind":"unknown","text":text}));
            }
        }
        if has("Null") {
            return Ok(json!({"kind":"literal","value":null}));
        }
        if has("StringLiteral") || has("NumberLiteral") {
            return Ok(json!({"kind":"literal","value":self.call("value",ty)?}));
        }
        if has("BooleanLiteral") {
            return Ok(json!({"kind":"literal","value":self.call("text",ty)?=="true"}));
        }
        for (flag, kind) in [
            ("Boolean", "boolean"),
            ("String", "string"),
            ("Number", "number"),
        ] {
            if has(flag) {
                return Ok(json!({"kind":kind}));
            }
        }
        let object = has("Object");
        if self.call("array", ty)? == true {
            let item = self.call("item", ty)?;
            return Ok(json!({"kind":"array","item":self.describe(&item,depth+1)?}));
        }
        if object {
            let info = self.call("object", ty)?;
            if info["tuple"] != true
                && info["indices"] == 0
                && info["count"].as_u64().is_some_and(|n| n <= 64)
                && self.call("calls", ty)? == 0
                && self.call("constructs", ty)? == 0
            {
                let mut fields = Vec::new();
                for prop in list(&self.call("fields", ty)?) {
                    let optional = prop["flags"].as_u64().unwrap_or_default() & self.optional != 0;
                    fields.push(json!({"name":prop["name"],"optional":optional,"shape":self.describe(&prop["type"],depth+1)?}));
                }
                fields.sort_by_cached_key(|p| {
                    p["name"]
                        .as_str()
                        .unwrap_or_default()
                        .encode_utf16()
                        .collect::<Vec<_>>()
                });
                return Ok(json!({"kind":"object","fields":fields}));
            }
        }
        Ok(json!({"kind":"unknown","text":self.call("text",ty)?}))
    }
    fn query(&mut self, report: &Value, version: &Value) -> Reply {
        let mut rows = Vec::new();
        let mut diagnostics = Vec::new();
        for config in list(&report["configs"]) {
            let open = self.exchange(json!({"op":"open","file":config}))?;
            if let Some(reason) = open["error"].as_str() {
                diagnostics.push(json!({"file":open["file"],"message":reason}));
                continue;
            }
            for batch in list(&report["queries"]) {
                let file = self.exchange(json!({"op":"file","file":batch[0]}))?;
                if let Some(reason) = file["error"].as_str() {
                    return Err(error(reason));
                }
                let queries = list(&batch[1]);
                let targets = targets(
                    file["value"]["text"].as_str().unwrap_or_default(),
                    list(&file["value"]["starts"]),
                    queries,
                );
                for (query, target) in queries.iter().zip(targets) {
                    let ty = match target {
                        Some(index) => self.call("at", &json!({"ref":index}))?,
                        None => Value::Null,
                    };
                    let mut row = query.clone();
                    row["type"] = if ty.is_null() {
                        "unknown".into()
                    } else {
                        self.call("text", &ty)?
                    };
                    row["shape"] = self.describe(&ty, 0)?;
                    rows.push(row);
                }
            }
        }
        Ok(json!({"status":"ok","compiler":version,"diagnostics":diagnostics,"inputTypes":rows}))
    }
}

pub(super) fn run(command: &mut Command, report: &Value, dir: &Path) -> Reply {
    let stderr = dir.join("compiler.stderr");
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(fs::File::create(&stderr).map_err(error)?)
        .spawn()
        .map_err(error)?;
    let result = (|| {
        let mut stdin = child.stdin.take().expect("piped compiler stdin");
        let mut stdout = BufReader::new(child.stdout.take().expect("piped compiler stdout"));
        if !report["queries"].is_array() {
            let mut graph = json!({});
            for scope in list(&report["scopes"]) {
                let observed = receive(&mut stdout)?;
                let files = super::sources::select(scope, &observed, &mut graph)?;
                writeln!(stdin, "{files}").map_err(error)?;
                stdin.flush().map_err(error)?;
            }
            drop(stdin);
            let mut result = receive(&mut stdout)?;
            super::sources::attach(&mut result, graph)?;
            return Ok(result);
        }
        let mut ready = receive(&mut stdout)?;
        let mut host = Host {
            stdin,
            stdout,
            flags: ready["TypeFlags"].take(),
            optional: ready["optional"].as_u64().unwrap_or_default(),
        };
        host.query(report, &ready["compiler"])
    })();
    if result.is_err() {
        let _ = child.kill();
    }
    if !child.wait().map_err(error)?.success() {
        let reason = fs::read_to_string(stderr).unwrap_or_default();
        if !reason.is_empty() {
            return Err(error(reason));
        }
        if result.is_ok() {
            return Err(error("compiler service exited unsuccessfully"));
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn byte_ranges_floor_partial_characters_and_first_visited_id_wins() {
        let queries = json!([{"id":"late","start":7},{"id":"early","start":1},{"id":"late","start":4},{"id":"none","start":6}]);
        assert_eq!(
            targets("😀abcx", &[json!(0), json!(2), json!(5)], list(&queries)),
            [Some(1), Some(0), Some(1), None]
        );
    }
}

#[cfg(test)]
mod installed {
    use super::*;
    #[test]
    fn input_shapes_keep_utf8_offsets_and_missing_file_metadata() {
        let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        if !workspace
            .join("node_modules/typescript/package.json")
            .is_file()
        {
            return;
        }
        let temp = tempfile::tempdir_in(workspace).expect("fixture");
        let root = temp.path();
        let source = "// 한글 😀\nexport const item: {name:string, active?:boolean, items:number[]} = {name:'ok',items:[]};";
        fs::write(root.join("index.ts"), source).expect("source");
        fs::write(
            root.join("tsconfig.json"),
            r#"{"compilerOptions":{"strict":true},"files":["index.ts"]}"#,
        )
        .expect("config");
        let at = source.find("item").expect("identifier");
        let spec = root.join("spec.json");
        fs::write(
            &spec,
            json!({"typeQueries":[
                {"id":"item","file":"index.ts","start":at,"end":at+4},
                {"id":"absent","file":"missing.ts","start":0,"end":1,"slotKind":"external"}
            ]})
            .to_string(),
        )
        .expect("spec");
        let result = TypeScript.facts(root, &spec).expect("query");
        let fields = &result["inputTypes"][0]["shape"]["fields"];
        assert_eq!(fields[0]["name"], "active");
        assert_eq!(fields[0]["optional"], true);
        assert_eq!(fields[1]["shape"]["item"]["kind"], "number");
        assert_eq!(result["inputTypes"][1]["slotKind"], "external");
        assert_eq!(result["inputTypes"][1]["shape"]["kind"], "unknown");
    }
}
