//! Project private model documents into public, self-contained evidence.
use super::{MODELS, omit, private::Homes, text};
use crate::{Result, files, repository};
use regex::Regex;
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    sync::{Mutex, PoisonError},
    thread,
};

const PAYLOAD: [&str; 5] = ["props", "propSources", "children", "attributes", "text"];

fn visit(v: &mut Value, action: &mut impl FnMut(&mut Value) -> Result) -> Result {
    match v {
        Value::Object(_) => {
            action(v)?;
            for child in v.as_object_mut().ok_or("Expected object")?.values_mut() {
                visit(child, action)?
            }
        }
        Value::Array(items) => {
            for child in items {
                visit(child, action)?
            }
        }
        Value::Null | Value::Bool(_) | Value::String(_) | Value::Number(_) => {}
    }
    Ok(())
}

fn prepare(v: &mut Value) -> Result {
    visit(v, &mut |v| {
        if text(v, "tag").eq_ignore_ascii_case("script") {
            v.as_object_mut()
                .ok_or("Expected object")?
                .retain(|k, _| !PAYLOAD.contains(&k.as_str()));
        }
        for field in ["props", "propSources"] {
            if let Some(attrs) = v.get_mut(field).and_then(Value::as_object_mut) {
                omit(attrs, "dangerouslySetInnerHTML");
            }
        }
        Ok(())
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Context {
    Plain,
    Code,
    Part,
    Token,
}

/// Where a value is. Its text is only put together when it matters, since a model has millions of
/// values.
#[derive(Clone, Copy)]
enum At<'a> {
    Root,
    Items(&'a At<'a>),
    Field(&'a At<'a>, &'a str),
}
impl std::fmt::Display for At<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Root => f.write_str("$"),
            Self::Items(parent) => write!(f, "{parent}[]"),
            Self::Field(parent, name) => write!(f, "{parent}.{name}"),
        }
    }
}

struct Policy<'a> {
    roots: &'a [String],
    private: Regex,
    homes: Homes,
    script: Regex,
    component: Regex,
}
impl Policy<'_> {
    fn names_a_home(&self, text: &str) -> bool {
        self.homes.found(text)
            || self
                .roots
                .iter()
                .any(|root| root.len() > 1 && text.contains(root))
    }

    fn inspect(&self, v: &Value, path: At<'_>, ctx: Context) -> Result {
        match v {
            Value::String(s) => ensure!(
                !self.private.is_match(s)
                    && (ctx == Context::Token || !self.script.is_match(s))
                    && !self.names_a_home(s),
                "Private path or script in Pages model at {path}"
            ),
            Value::Array(a) => {
                for child in a {
                    self.inspect(
                        child,
                        At::Items(&path),
                        if child.is_array() {
                            Context::Plain
                        } else {
                            ctx
                        },
                    )?
                }
            }
            Value::Object(o) => {
                ensure!(
                    !text(v, "tag").eq_ignore_ascii_case("script")
                        || !PAYLOAD.iter().any(|k| o.contains_key(*k)),
                    "Script payload in Pages model at {path}"
                );
                for (k, child) in o {
                    let key = k.as_str();
                    ensure!(
                        !key.contains(['/', '\\']) || !self.names_a_home(key),
                        "Private path in a field name in Pages model at {path}"
                    );
                    ensure!(
                        !matches!(
                            key,
                            "executedDocument"
                                | "dangerouslySetInnerHTML"
                                | "__html"
                                | "bootstrapJs"
                                | "artifactRoot"
                                | "routeShells"
                        ),
                        "Execution payload in Pages model at {path}.{key}"
                    );
                    let next = if child.as_array().is_some_and(|a| a.len() == 1) {
                        if key == "children"
                            && v["kind"] == "element"
                            && v["tag"] == "code"
                            && self.component.is_match(&path.to_string())
                        {
                            Context::Code
                        } else if key == "parts" && ctx == Context::Code && v["kind"] == "text" {
                            Context::Part
                        } else {
                            Context::Plain
                        }
                    } else if child == "<script>"
                        && ((key == "text"
                            && v["tag"] == "code"
                            && path.to_string() == "$.cells[].renderTree[]")
                            || (key == "value"
                                && v["kind"] == "literal"
                                && ctx == Context::Part
                                && matches!(path, At::Items(At::Field(_, "parts")))))
                    {
                        Context::Token
                    } else {
                        Context::Plain
                    };
                    let field = match key {
                        _ if is_plain_name(key) => key,
                        _ => "*",
                    };
                    self.inspect(child, At::Field(&path, field), next)?;
                }
            }
            Value::Null | Value::Bool(_) | Value::Number(_) => {}
        }
        Ok(())
    }
}

/// A field name that an error may show. Any other name may itself be private.
fn is_plain_name(key: &str) -> bool {
    key.len() <= 40
        && key.starts_with(|c: char| c.is_ascii_lowercase())
        && key.chars().all(|c| c.is_ascii_alphanumeric())
}

/// Refuses a published file that holds a private path or a script. The error names the file and
/// the field, never the value.
pub(super) fn check_file(file: &str, v: &Value, roots: &[String]) -> Result {
    check(v, roots).map_err(|error| format!("{file}: {error}").into())
}

pub(super) fn check(v: &Value, roots: &[String]) -> Result {
    Policy {
        roots,
        private: Regex::new(r"(?i)file:///|^/(private|tmp|var/folders)/")?,
        homes: Homes::new()?,
        script: Regex::new(r"(?i-u:<script\b)")?,
        component: Regex::new(r"^\$\.components\[\]\.root(\.children\[\])*$")?,
    }
    .inspect(v, At::Root, Context::Plain)
}

fn image(path: &Path) -> Result<Vec<u8>> {
    #[cfg(unix)]
    let file = {
        use rustix::fs::{Mode, OFlags, open};
        fs::File::from(open(
            path,
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK,
            Mode::empty(),
        )?)
    };
    #[cfg(not(unix))]
    let file = {
        ensure!(
            files::is_plain_file(path),
            "Invalid product illustration file"
        );
        fs::File::open(path)?
    };
    let meta = file.metadata()?;
    #[cfg(unix)]
    ensure!(
        std::os::unix::fs::MetadataExt::nlink(&meta) == 1,
        "Invalid product illustration file"
    );
    ensure!(
        meta.is_file() && (1..=65536).contains(&meta.len()),
        "Invalid product illustration file"
    );
    let mut bytes = vec![];
    file.take(65537).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 == meta.len(),
        "Incomplete product illustration"
    );
    Ok(bytes)
}

struct Product {
    src: String,
    asset: String,
    data: Vec<u8>,
}
fn approved() -> Result<Vec<Product>> {
    ["tea.svg", "rice.svg"]
        .into_iter()
        .map(|name| {
            let data = image(
                &repository()
                    .join("examples/locale-products/public")
                    .join(name),
            )?;
            Ok(Product {
                src: format!("/{name}"),
                asset: format!("asset-{}.svg", files::hex(&data)),
                data,
            })
        })
        .collect()
}
fn product<'a>(products: &'a [Product], node: &Value) -> Option<&'a Product> {
    let src = &node["props"]["src"];
    products
        .iter()
        .find(|p| src["kind"] == "literal" && src["value"] == p.src)
}
fn matches(node: &Value, p: &Product) -> bool {
    let asset = &node["props"]["assetSrc"];
    asset["kind"] == "literal" && asset["value"] == p.asset
}

pub(super) fn stage(run: &Path, dest: &Path) -> Result {
    let products = approved()?;
    for name in MODELS {
        let mut seen = std::collections::BTreeSet::new();
        let mut model = files::json(&dest.join(name))?;
        visit(&mut model, &mut |node| {
            if node["props"].get("assetSrc").is_some() {
                let p = product(&products, node)
                    .filter(|p| {
                        node["kind"] == "element" && node["tag"] == "img" && matches(node, p)
                    })
                    .ok_or_else(|| format!("Unexpected product image reference in {name}"))?;
                seen.insert(&p.asset);
            }
            Ok(())
        })?;
        ensure!(
            seen.len() == products.len(),
            "Missing product image reference in {name}"
        );
    }
    for p in &products {
        ensure!(
            image(&run.join(&p.asset))? == p.data,
            "Product illustration digest mismatch"
        );
        ensure!(
            fs::symlink_metadata(dest.join(&p.asset))
                .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound),
            "Product image destination already exists"
        );
    }
    for p in products {
        fs::File::create_new(dest.join(p.asset))?.write_all(&p.data)?;
    }
    Ok(())
}

fn note(notes: &mut Vec<Value>, node: &Value, code: &str, message: &str) {
    let mut item = json!({"code":code,"message":message});
    if let Some(loc) = node.get("location") {
        item["location"] = loc.clone();
    }
    notes.push(item)
}

pub(super) fn project(model: &mut Value, products: bool) -> Result {
    let approved = if products { approved()? } else { vec![] };
    let mut notes = vec![];
    if let Some(components) = model.get_mut("components") {
        visit(components, &mut |node| {
            if node["kind"] == "element"
                && node["tag"] == "img"
                && node["props"].get("assetSrc").is_some()
            {
                if let Some(p) = product(&approved, node) {
                    ensure!(matches(node, p), "Conflicting approved image reference");
                } else {
                    omit(
                        node["props"]
                            .as_object_mut()
                            .ok_or("Missing image properties")?,
                        "assetSrc",
                    );
                    note(
                        &mut notes,
                        node,
                        "archive-image-unavailable",
                        "Image unavailable because this archive does not ship the asset.",
                    );
                }
            }
            Ok(())
        })?;
    }
    if let Some(faces) = model
        .pointer_mut("/documentStyle/fontFaces")
        .and_then(Value::as_array_mut)
    {
        for face in faces {
            let mut dropped = false;
            if let Some(sources) = face.get_mut("sources").and_then(Value::as_array_mut) {
                for src in sources.iter_mut().filter(|s| s.get("asset").is_some()) {
                    dropped = true;
                    let local = src["kind"] == "asset";
                    if local {
                        src["kind"] = "unavailable".into();
                    }
                    let address = if local { "path" } else { "url" };
                    src.as_object_mut()
                        .ok_or("Invalid font source")?
                        .retain(|k, _| {
                            matches!(k.as_str(), "kind" | "format" | "tech" | "license")
                                || k == address
                        });
                }
            }
            if dropped {
                note(
                    &mut notes,
                    face,
                    "archive-font-unavailable",
                    "Font unavailable because this archive does not ship the file.",
                );
            }
        }
    }
    if !notes.is_empty() {
        if model["diagnostics"].is_null() {
            model["diagnostics"] = json!([])
        }
        model["diagnostics"]
            .as_array_mut()
            .ok_or("Invalid diagnostics")?
            .extend(notes);
    }
    prepare(model)
}

pub(super) fn roots() -> Result<Vec<String>> {
    Ok([
        std::env::current_dir()?,
        std::env::home_dir().ok_or("Missing home")?,
    ]
    .map(|p| p.display().to_string())
    .to_vec())
}
/// Publishes one model, after `check` looked at it. An expanded model of 160 MB takes 2 GB, and
/// the allocator keeps that for the thread that asked for it. So only one model is open at a time,
/// always in a new thread, which takes over what the last one left.
pub(super) fn publish(
    input: &Path,
    output: &Path,
    home: &str,
    [expanded, products]: [bool; 2],
    check: impl FnOnce(&Value) -> Result + Send,
) -> Result {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let work = || {
        let model = projected(input, output, home, expanded, products)?;
        check(&model)
    };
    thread::scope(|scope| {
        let work = scope.spawn(|| work().map_err(|error| error.to_string()));
        work.join().map_err(|_| "A projection panicked")?
    })
    .map_err(Into::into)
}
fn projected(
    input: &Path,
    output: &Path,
    home: &str,
    expanded: bool,
    products: bool,
) -> Result<Value> {
    let mut model: Value = files::json(input)?;
    ensure!(
        !expanded || model["environment"]["scrollbar"]["type"] == "overlay",
        "Missing Pages overlay environment"
    );
    project(&mut model, products)?;
    let mut private = roots()?;
    private.extend([
        home.to_owned(),
        input
            .parent()
            .ok_or("Missing parent")?
            .display()
            .to_string(),
    ]);
    let file = output.file_name().ok_or("Missing file name")?;
    check_file(&file.to_string_lossy(), &model, &private)?;
    fs::write(output, files::compact(&model)?)?;
    Ok(model)
}
