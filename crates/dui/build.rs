use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};

fn collect_files(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .expect("read viewer dist dir")
        .filter_map(Result::ok)
        .collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        if path.is_symlink() {
            continue;
        }
        if path.is_dir() {
            collect_files(root, &path, out);
        } else if path.is_file() {
            let rel = path
                .strip_prefix(root)
                .expect("strip prefix")
                .to_string_lossy()
                .replace('\\', "/");
            out.push((format!("/{rel}"), path));
        }
    }
}

// Emit one MIME table for both embedded and runtime viewer assets.
const VIEWER_MIME: &[(&str, &str)] = &[
    ("html", "text/html; charset=utf-8"),
    ("js", "application/javascript; charset=utf-8"),
    ("mjs", "application/javascript; charset=utf-8"),
    ("wasm", "application/wasm"),
    ("css", "text/css; charset=utf-8"),
    ("svg", "image/svg+xml"),
    ("png", "image/png"),
    ("json", "application/json; charset=utf-8"),
    ("woff2", "font/woff2"),
    ("ttf", "font/ttf"),
];

fn git(root: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .current_dir(root)
        .args(args)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

fn build_version(root: &Path) -> String {
    let base = env!("CARGO_PKG_VERSION");
    let expected = format!("v{base}");
    let requested = env::var("DUI_VERSION").unwrap_or_default();
    // An archive nested inside another checkout must not inherit its tags.
    let checkout = root.join(".git").exists();
    if checkout {
        let mut paths = vec![
            "HEAD".to_owned(),
            "refs/tags".to_owned(),
            "packed-refs".to_owned(),
        ];
        if let Some(branch) = git(root, &["symbolic-ref", "-q", "HEAD"]) {
            paths.push(branch);
        }
        for name in paths {
            if let Some(path) = git(
                root,
                &["rev-parse", "--path-format=absolute", "--git-path", &name],
            ) {
                let path = Path::new(&path);
                // A packed branch has no loose ref yet. Its next commit creates one.
                let watch = path.ancestors().find(|candidate| candidate.exists());
                if let Some(watch) = watch
                    && (watch == path || name.starts_with("refs/"))
                {
                    println!("cargo:rerun-if-changed={}", watch.display());
                }
            }
        }
        let tags = git(root, &["tag", "--points-at", "HEAD"]).expect("read Git tags at HEAD");
        let mut release = false;
        for tag in tags.lines().filter(|tag| {
            tag.starts_with('v') && dui_core::version::SemVerTag::parse(tag).is_some()
        }) {
            assert_eq!(
                tag, expected,
                "release tag must match the Cargo workspace version"
            );
            release = true;
        }
        if release {
            assert!(
                requested.is_empty() || requested == expected || requested == base,
                "DUI_VERSION must match the release tag"
            );
            return base.to_owned();
        }
    }
    assert!(
        requested.is_empty(),
        "DUI_VERSION requires a matching stable tag at HEAD"
    );
    if checkout {
        let sha = git(root, &["rev-parse", "--short=12", "HEAD"]).expect("read build revision");
        format!("{base}-dev+{sha}")
    } else {
        format!("{base}-dev")
    }
}

fn unquote_toml_string(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let inner = trimmed.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next()? {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                other => out.push(other),
            }
        } else {
            out.push(ch);
        }
    }
    Some(out)
}

fn parse_toml_string_array(raw: &str) -> Option<Vec<String>> {
    let inner = raw.trim().strip_prefix('[')?.strip_suffix(']')?.trim();
    if inner.is_empty() {
        return Some(Vec::new());
    }
    let mut out = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut escaped = false;
    for ch in inner.chars() {
        if in_quotes {
            current.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_quotes = false;
            }
        } else if ch == '"' {
            in_quotes = true;
            current.push(ch);
        } else if ch == ',' {
            if !current.trim().is_empty() {
                out.push(unquote_toml_string(&current)?);
            }
            current.clear();
        } else {
            current.push(ch);
        }
    }
    if !current.trim().is_empty() {
        out.push(unquote_toml_string(&current)?);
    }
    Some(out)
}

fn json_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

enum TomlValue {
    String(String),
    StringArray(Vec<String>),
    Integer(u64),
    Bool(bool),
}

impl TomlValue {
    fn to_json(&self) -> String {
        match self {
            Self::String(text) => json_escape(text),
            Self::StringArray(items) => {
                let encoded: Vec<String> = items.iter().map(|item| json_escape(item)).collect();
                format!("[{}]", encoded.join(","))
            }
            Self::Integer(value) => value.to_string(),
            Self::Bool(value) => if *value { "true" } else { "false" }.to_owned(),
        }
    }
}

struct ParsedStack {
    fields: BTreeMap<String, TomlValue>,
    subtables: BTreeMap<String, BTreeMap<String, TomlValue>>,
}

fn strip_toml_comment(raw: &str) -> &str {
    let mut in_quotes = false;
    let mut escaped = false;
    for (idx, ch) in raw.char_indices() {
        if in_quotes {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_quotes = false;
            }
        } else if ch == '"' {
            in_quotes = true;
        } else if ch == '#' {
            return raw[..idx].trim();
        }
    }
    raw.trim()
}

fn parse_toml_value(raw: &str, key: &str, line_no: usize) -> TomlValue {
    let value = raw.trim();
    if value.starts_with('[') {
        let items = parse_toml_string_array(value)
            .unwrap_or_else(|| panic!("invalid string array for {key} at stacks.toml:{line_no}"));
        TomlValue::StringArray(items)
    } else if value.starts_with('"') {
        let text = unquote_toml_string(value)
            .unwrap_or_else(|| panic!("invalid string value for {key} at stacks.toml:{line_no}"));
        TomlValue::String(text)
    } else if value == "true" {
        TomlValue::Bool(true)
    } else if value == "false" {
        TomlValue::Bool(false)
    } else if let Ok(number) = value.parse::<u64>() {
        TomlValue::Integer(number)
    } else {
        panic!("unsupported TOML value for {key} at stacks.toml:{line_no}: {value}");
    }
}

fn render_json_object(pairs: &[(String, String)]) -> String {
    let encoded: Vec<String> = pairs
        .iter()
        .map(|(k, v)| format!("{}:{}", json_escape(k), v))
        .collect();
    format!("{{{}}}", encoded.join(","))
}

fn parse_stacks(text: &str) -> Vec<ParsedStack> {
    let mut schema_version: Option<u64> = None;
    let mut stacks: Vec<ParsedStack> = Vec::new();
    let mut active_subtable: Option<String> = None;

    for (index, raw_line) in text.lines().enumerate() {
        let line_no = index + 1;
        let line = strip_toml_comment(raw_line);
        if line.is_empty() {
            continue;
        }
        if line == "[[stack]]" {
            stacks.push(ParsedStack {
                fields: BTreeMap::new(),
                subtables: BTreeMap::new(),
            });
            active_subtable = None;
            continue;
        }
        if let Some(sub) = line
            .strip_prefix("[stack.")
            .and_then(|rest| rest.strip_suffix(']'))
        {
            assert!(
                !sub.is_empty() && !sub.contains('.'),
                "invalid stack subtable header at stacks.toml:{line_no}: {line}"
            );
            let stack = stacks
                .last_mut()
                .unwrap_or_else(|| panic!("subtable before [[stack]] at stacks.toml:{line_no}"));
            assert!(
                !stack.subtables.contains_key(sub),
                "duplicate subtable [stack.{sub}] at stacks.toml:{line_no}"
            );
            stack.subtables.insert(sub.to_owned(), BTreeMap::new());
            active_subtable = Some(sub.to_owned());
            continue;
        }
        assert!(
            !line.starts_with('['),
            "unexpected table header at stacks.toml:{line_no}: {line}"
        );
        let (key, value) = line
            .split_once('=')
            .unwrap_or_else(|| panic!("expected key = value at stacks.toml:{line_no}: {line}"));
        let key = key.trim();
        let parsed = parse_toml_value(value, key, line_no);

        if stacks.is_empty() {
            if key == "schema_version" {
                let TomlValue::Integer(version) = parsed else {
                    panic!("schema_version must be an integer at stacks.toml:{line_no}");
                };
                schema_version = Some(version);
            } else {
                panic!("unexpected top-level key {key} at stacks.toml:{line_no}");
            }
            continue;
        }

        let stack = stacks.last_mut().expect("active stack");
        let target = match active_subtable.as_deref() {
            Some(sub) => stack.subtables.get_mut(sub).expect("active subtable"),
            None => &mut stack.fields,
        };
        assert!(
            target.insert(key.to_owned(), parsed).is_none(),
            "duplicate key {key} at stacks.toml:{line_no}"
        );
    }

    assert_eq!(
        schema_version,
        Some(1),
        "stacks.toml must declare schema_version = 1"
    );
    stacks
}

impl ParsedStack {
    fn id(&self) -> &str {
        match self.fields.get("id") {
            Some(TomlValue::String(id)) if !id.trim().is_empty() => id.as_str(),
            _ => panic!("every [[stack]] in stacks.toml must declare a non-empty string id"),
        }
    }

    fn packages(&self) -> &[String] {
        let stack_id = self.id();
        match self.fields.get("packages") {
            Some(TomlValue::StringArray(items)) => {
                for item in items {
                    assert!(
                        !item.trim().is_empty(),
                        "stack {stack_id:?} contains an empty package entry in stacks.toml"
                    );
                }
                items.as_slice()
            }
            None => &[],
            Some(_) => panic!("stack {stack_id:?} packages must be a string array in stacks.toml"),
        }
    }

    fn to_json(&self) -> String {
        let mut pairs = json_pairs(&self.fields);
        for (name, fields) in &self.subtables {
            pairs.push((name.clone(), render_json_object(&json_pairs(fields))));
        }
        render_json_object(&pairs)
    }
}

fn json_pairs(fields: &BTreeMap<String, TomlValue>) -> Vec<(String, String)> {
    fields
        .iter()
        .map(|(key, value)| (key.clone(), value.to_json()))
        .collect()
}

fn compile_stacks_metadata(root: &Path, out_dir: &Path) {
    let stacks_path = root.join("stacks.toml");
    println!("cargo:rerun-if-changed={}", stacks_path.display());
    let stacks = parse_stacks(&fs::read_to_string(&stacks_path).expect("read stacks.toml"));

    let mut seen_ids = BTreeSet::new();
    let mut rendered_stacks = Vec::with_capacity(stacks.len());
    let mut rendered_build_configs = Vec::new();
    let mut rendered_route_records = Vec::new();

    for stack in &stacks {
        let stack_id = stack.id();
        assert!(
            seen_ids.insert(stack_id.to_owned()),
            "duplicate stack id {stack_id:?} in stacks.toml"
        );
        let packages = stack.packages();
        rendered_stacks.push(stack.to_json());

        if let Some(build_config) = stack.subtables.get("build_config") {
            let mut pairs = vec![("stack_id".to_owned(), json_escape(stack_id))];
            pairs.extend(json_pairs(build_config));
            rendered_build_configs.push(render_json_object(&pairs));
        }

        if let Some(route_records) = stack.subtables.get("route_records") {
            let mut pairs = vec![
                ("stack_id".to_owned(), json_escape(stack_id)),
                (
                    "packages".to_owned(),
                    TomlValue::StringArray(packages.to_vec()).to_json(),
                ),
            ];
            pairs.extend(json_pairs(route_records));
            rendered_route_records.push(render_json_object(&pairs));
        }
    }

    for (name, items) in [
        ("stacks-metadata.json", rendered_stacks),
        ("stacks-build-configs.json", rendered_build_configs),
        ("stacks-route-records.json", rendered_route_records),
    ] {
        fs::write(out_dir.join(name), format!("[{}]\n", items.join(",")))
            .unwrap_or_else(|error| panic!("write {name}: {error}"));
    }
}

fn main() {
    // From the environment of the run, not compiled in: worktrees that share a target folder
    // share this program, and each has to bundle its own files.
    println!("cargo:rerun-if-env-changed=CARGO_MANIFEST_DIR");
    let manifest_dir = env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    let root = Path::new(&manifest_dir).join("../..");
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    println!("cargo:rerun-if-env-changed=DUI_VERSION");
    println!("cargo:rustc-env=DUI_VERSION={}", build_version(&root));
    compile_stacks_metadata(&root, &out_dir);

    for path in [
        "adapters",
        "tsconfig.json",
        "package.json",
        "package-lock.json",
        "node_modules/typescript/package.json",
        "schemas/source-model.v1.schema.json",
    ] {
        println!("cargo:rerun-if-changed={}", root.join(path).display());
    }
    compile_adapters(&root, &out_dir);
    bundle_graphql_proof(&root, &out_dir);
    embed_viewer(&root, &out_dir);
}

/// Compiles the TypeScript adapters the binary embeds with the project's own compiler.
fn compile_adapters(root: &Path, out_dir: &Path) {
    let compiler = root.join("node_modules/typescript/bin/tsc");
    let version = Command::new("node")
        .arg(&compiler)
        .arg("--version")
        .output()
        .expect("Node is required to build the adapters");
    assert!(
        version.status.success()
            && String::from_utf8_lossy(&version.stdout).starts_with("Version 7."),
        "Install the project's TypeScript 7 build dependencies with npm ci"
    );
    let status = Command::new("node")
        .arg(compiler)
        .current_dir(root)
        .args(["--project", "tsconfig.json", "--outDir"])
        .arg(out_dir)
        .status()
        .expect("could not run TypeScript");
    assert!(status.success(), "TypeScript adapter build failed");
    let shared_compiler_discovery = root.join("adapters/typescript-compiler-discovery.mjs");
    assert!(
        shared_compiler_discovery.is_file(),
        "shared TypeScript compiler discovery adapter is required"
    );
    fs::copy(
        shared_compiler_discovery,
        out_dir.join("typescript-compiler-discovery.mjs"),
    )
    .expect("copy shared TypeScript compiler discovery adapter");
}

/// Bundles the GraphQL shape proof with the library it needs, and that library's licence.
fn bundle_graphql_proof(root: &Path, out_dir: &Path) {
    let graphql_proof = root.join("adapters/graphql-shape/proof.mts");
    let esbuild = root.join("node_modules/esbuild/bin/esbuild");
    println!("cargo:rerun-if-changed={}", graphql_proof.display());
    println!("cargo:rerun-if-changed={}", esbuild.display());
    println!(
        "cargo:rerun-if-changed={}",
        root.join("node_modules/graphql/LICENSE").display()
    );
    let bundled = out_dir.join("graphql-shape-proof.mjs");
    let status = Command::new(&esbuild)
        .arg(&graphql_proof)
        .args(["--bundle", "--platform=node", "--format=esm", "--minify"])
        .arg(format!("--outfile={}", bundled.display()))
        .status()
        .expect("could not bundle the GraphQL shape proof helper");
    assert!(status.success(), "GraphQL shape proof bundle failed");
    let license = fs::read_to_string(root.join("node_modules/graphql/LICENSE"))
        .expect("graphql license text");
    let mut source = fs::read_to_string(&bundled).expect("bundled GraphQL shape proof");
    source.push_str("\n/*\n");
    source.push_str(&license);
    source.push_str("\n*/\n");
    fs::write(&bundled, source).expect("write licensed GraphQL shape proof");
}

/// Embeds the prebuilt GPUI viewer in a release build; other builds embed none.
fn embed_viewer(root: &Path, out_dir: &Path) {
    println!("cargo:rerun-if-env-changed=DUI_EMBED_GPUI_WASM");
    println!("cargo:rerun-if-env-changed=DUI_GPUI_WEB_DIR");
    let embed_gpui = env::var("DUI_EMBED_GPUI_WASM").as_deref() == Ok("1");

    let gpui = embed_gpui.then(|| {
        let dir = env::var_os("DUI_GPUI_WEB_DIR")
            .filter(|p| !p.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("adapters/render-gpui/target/web"));
        let dir = root
            .join(dir)
            .canonicalize()
            .expect("missing prebuilt GPUI web directory");
        println!("cargo:rerun-if-changed={}", dir.display());
        assert!(
            dir.join("index.html").is_file()
                && !dir.join("index.html").is_symlink()
                && fs::read_dir(&dir)
                    .expect("read GPUI bundle")
                    .flatten()
                    .any(|e| {
                        let path = e.path();
                        path.extension().is_some_and(|ext| ext == "wasm")
                            && path.is_file()
                            && !path.is_symlink()
                    }),
            "expected index.html and a .wasm file in the prebuilt GPUI bundle"
        );
        dir
    });
    write_assets(&out_dir.join("gpui_web_assets.rs"), gpui.as_deref());
    println!(
        "cargo:rustc-env=DUI_HAS_EMBEDDED_GPUI={}",
        if gpui.is_some() { "1" } else { "0" }
    );
    fs::write(out_dir.join("viewer_mime.rs"), format!("{VIEWER_MIME:?}"))
        .expect("write viewer MIME table");
}

fn write_assets(generated: &Path, dir: Option<&Path>) {
    let mut files = Vec::new();
    if let Some(dir) = dir {
        collect_files(dir, dir, &mut files);
    }
    let mut file = File::create(generated).expect("create viewer asset table");
    if files.is_empty() {
        writeln!(
            file,
            "pub fn asset(_: &str) -> Option<&'static [u8]> {{ None }}"
        )
        .expect("write empty viewer");
        return;
    }
    writeln!(
        file,
        "pub fn asset(path: &str) -> Option<&'static [u8]> {{ match path {{"
    )
    .expect("write header");
    for (url, disk) in files {
        writeln!(file, "{url:?} => Some(include_bytes!({disk:?})),").expect("write asset");
    }
    writeln!(file, "_ => None, }} }}").expect("write end match");
}
