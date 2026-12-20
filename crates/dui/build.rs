use std::{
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

fn compile_stacks_build_configs(root: &Path, out_dir: &Path) {
    let stacks_path = root.join("stacks.toml");
    println!("cargo:rerun-if-changed={}", stacks_path.display());
    let text = fs::read_to_string(&stacks_path).expect("read stacks.toml");
    let mut configs: Vec<Vec<(String, String)>> = Vec::new();
    let mut current_stack_id = String::new();
    let mut in_build_config = false;
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == "[[stack]]" {
            in_build_config = false;
            current_stack_id.clear();
            continue;
        }
        if line == "[stack.build_config]" {
            in_build_config = true;
            configs.push(vec![(
                "stack_id".to_owned(),
                json_escape(&current_stack_id),
            )]);
            continue;
        }
        if line.starts_with('[') {
            in_build_config = false;
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        if !in_build_config {
            if key == "id"
                && let Some(parsed) = unquote_toml_string(value)
            {
                current_stack_id = parsed;
            }
            continue;
        }
        let json_val = if value.starts_with('[') {
            let items = parse_toml_string_array(value)
                .unwrap_or_else(|| panic!("invalid string array for {key} in stacks.toml"));
            let encoded: Vec<String> = items.iter().map(|item| json_escape(item)).collect();
            format!("[{}]", encoded.join(","))
        } else {
            let text = unquote_toml_string(value)
                .unwrap_or_else(|| panic!("invalid string value for {key} in stacks.toml"));
            json_escape(&text)
        };
        if let Some(entry) = configs.last_mut() {
            entry.push((key.to_owned(), json_val));
        }
    }
    let rendered: Vec<String> = configs
        .iter()
        .map(|fields| {
            let pairs: Vec<String> = fields
                .iter()
                .map(|(k, v)| format!("{}:{}", json_escape(k), v))
                .collect();
            format!("{{{}}}", pairs.join(","))
        })
        .collect();
    fs::write(
        out_dir.join("stacks-build-configs.json"),
        format!("[{}]\n", rendered.join(",")),
    )
    .expect("write stacks-build-configs.json");
}

/// `[stack.route_records]` tables: which executed route-record fields mean what, per stack,
/// with the stack's package list so adapters select a table from package evidence.
fn compile_stacks_route_records(root: &Path, out_dir: &Path) {
    let text = fs::read_to_string(root.join("stacks.toml")).expect("read stacks.toml");
    let mut rendered = Vec::new();
    let mut stack_id = String::new();
    let mut packages = Vec::new();
    let mut fields: Option<Vec<(String, String)>> = None;
    let flush = |fields: &mut Option<Vec<(String, String)>>,
                 stack_id: &str,
                 packages: &[String],
                 rendered: &mut Vec<String>| {
        if let Some(fields) = fields.take() {
            let mut pairs = vec![
                format!("\"stack_id\":{}", json_escape(stack_id)),
                format!(
                    "\"packages\":[{}]",
                    packages
                        .iter()
                        .map(|p| json_escape(p))
                        .collect::<Vec<_>>()
                        .join(",")
                ),
            ];
            pairs.extend(
                fields
                    .iter()
                    .map(|(k, v)| format!("{}:{}", json_escape(k), v)),
            );
            rendered.push(format!("{{{}}}", pairs.join(",")));
        }
    };
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            if line == "[[stack]]" {
                flush(&mut fields, &stack_id, &packages, &mut rendered);
                stack_id.clear();
                packages.clear();
            } else if line == "[stack.route_records]" {
                fields = Some(Vec::new());
            } else if fields.is_some() {
                flush(&mut fields, &stack_id, &packages, &mut rendered);
            }
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        if let Some(entries) = fields.as_mut() {
            let text = unquote_toml_string(value)
                .unwrap_or_else(|| panic!("invalid string value for {key} in stacks.toml"));
            entries.push((key.to_owned(), json_escape(&text)));
        } else if key == "id"
            && let Some(parsed) = unquote_toml_string(value)
        {
            stack_id = parsed;
        } else if key == "packages" {
            packages = parse_toml_string_array(value).unwrap_or_default();
        }
    }
    flush(&mut fields, &stack_id, &packages, &mut rendered);
    fs::write(
        out_dir.join("stacks-route-records.json"),
        format!("[{}]\n", rendered.join(",")),
    )
    .expect("write stacks-route-records.json");
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    println!("cargo:rerun-if-env-changed=DUI_VERSION");
    println!("cargo:rustc-env=DUI_VERSION={}", build_version(&root));
    compile_stacks_build_configs(&root, &out_dir);
    compile_stacks_route_records(&root, &out_dir);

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
        .current_dir(&root)
        .args(["--project", "tsconfig.json", "--outDir"])
        .arg(&out_dir)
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

    println!("cargo:rerun-if-env-changed=DUI_EMBED_GPUI_WASM");
    println!("cargo:rerun-if-env-changed=DUI_GPUI_WEB_DIR");
    println!("cargo:rerun-if-env-changed=DUI_EMBED_CANVAS");
    println!("cargo:rerun-if-env-changed=DUI_SKIP_CANVAS");

    let embed_gpui = env::var("DUI_EMBED_GPUI_WASM").as_deref() == Ok("1");
    let embed_canvas_override = env::var("DUI_EMBED_CANVAS").as_deref() == Ok("1");
    let skip_canvas = env::var("DUI_SKIP_CANVAS").as_deref() == Ok("1");
    let canvas_dir = root.join("apps/canvas");
    let embed_canvas = embed_canvas_override
        || (!embed_gpui && !skip_canvas && canvas_dir.join("package.json").is_file());

    // Build and embed the React + @de-novo/canvas viewer (`apps/canvas`) when enabled.
    if embed_canvas {
        for path in [
            "apps/canvas/src",
            "apps/canvas/index.html",
            "apps/canvas/vite.config.ts",
            "apps/canvas/package.json",
            "apps/canvas/package-lock.json",
        ] {
            println!("cargo:rerun-if-changed={}", root.join(path).display());
        }
        let vite_bin = canvas_dir.join("node_modules/vite/bin/vite.js");
        assert!(
            vite_bin.is_file(),
            "Install apps/canvas dependencies with npm ci --prefix apps/canvas"
        );
        let canvas_out = out_dir.join("canvas-dist");
        let canvas_status = Command::new("node")
            .arg(&vite_bin)
            .current_dir(&canvas_dir)
            .args(["build", "--emptyOutDir", "--outDir"])
            .arg(&canvas_out)
            .status()
            .expect("could not run Vite to build apps/canvas");
        assert!(canvas_status.success(), "apps/canvas Vite build failed");

        // Apache-2.0 requires the license text to accompany the work, and the
        // canvas package also carries a NOTICE file. Embed both exact files with
        // the viewer assets so every binary built from this crate carries them.
        let canvas_notices = canvas_out.join("licenses/de-novo-canvas");
        fs::create_dir_all(&canvas_notices).expect("create canvas license directory");
        for name in ["LICENSE", "NOTICE"] {
            let source = canvas_dir.join("node_modules/@de-novo/canvas").join(name);
            assert!(
                source.is_file(),
                "@de-novo/canvas must ship its {name} file"
            );
            fs::copy(&source, canvas_notices.join(name)).expect("copy canvas license notice");
        }

        write_assets(&out_dir.join("canvas_assets.rs"), Some(&canvas_out));
    } else {
        write_assets(&out_dir.join("canvas_assets.rs"), None);
    }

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
        "cargo:rustc-env=DUI_HAS_EMBEDDED_CANVAS={}",
        if embed_canvas { "1" } else { "0" }
    );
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
