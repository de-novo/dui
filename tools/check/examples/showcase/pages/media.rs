//! Fonts and images that the published archive cannot ship.
use super::{rows, text};
use crate::{Result, files, repository};
use serde_json::{Value, json};
use std::{collections::BTreeSet, fs, io::Read, path::Path};

fn diagnose(model: &mut Value, found: Vec<Value>) {
    if found.is_empty() {
        return;
    }
    if let Some(list) = model["diagnostics"].as_array_mut() {
        list.extend(found);
    } else {
        model["diagnostics"] = found.into();
    }
}

fn diagnostic(code: &str, message: &str, location: Option<&Value>) -> Value {
    let mut entry = json!({"code":code,"message":message});
    if let Some(location) = location {
        entry["location"] = location.clone();
    }
    entry
}

/// The source without its archived bytes: a project file as `unavailable` with its path.
fn declared(source: &Value) -> Value {
    let asset = source["kind"] == "asset";
    let mut result = json!({"kind": if asset { "unavailable".into() } else { source["kind"].clone() }});
    for key in [
        if asset { "path" } else { "url" },
        "format",
        "tech",
        "license",
    ] {
        if let Some(value) = source.get(key) {
            result[key] = value.clone();
        }
    }
    result
}

/// The archive does not ship the font files of the demo projects: each has a licence of its own,
/// and the archive carries only the project's. The published model keeps where a page takes a
/// font from, so the viewer names the font as missing and does not ask for the file.
pub(crate) fn project_fonts(model: &mut Value) {
    let mut found = Vec::new();
    let faces = model
        .get_mut("documentStyle")
        .and_then(|style| style.get_mut("fontFaces"))
        .and_then(Value::as_array_mut);
    for face in faces.into_iter().flatten() {
        let shipped = |source: &Value| source.get("asset").is_some();
        let Some(sources) = face["sources"]
            .as_array_mut()
            .filter(|sources| sources.iter().any(shipped))
        else {
            continue;
        };
        for source in sources.iter_mut().filter(|source| shipped(source)) {
            *source = declared(source);
        }
        found.push(diagnostic(
            "archive-font-unavailable",
            "Font unavailable because this archive does not ship the file.",
            face.get("location"),
        ));
    }
    diagnose(model, found);
}

/// One of the two repository-owned illustrations. An asset name or source URL supplied by a model
/// is never resolved as a path.
pub(crate) struct Product {
    source: String,
    pub(crate) asset: String,
    pub(crate) data: Vec<u8>,
}

/// Reads a small regular file that nothing else links to.
fn read_image(file: &Path) -> Result<Vec<u8>> {
    let failed = |error| format!("{}: {error}", file.display());
    let named = fs::symlink_metadata(file).map_err(failed)?;
    let alone = |info: &fs::Metadata| {
        #[cfg(unix)]
        return std::os::unix::fs::MetadataExt::nlink(info) == 1;
        #[cfg(not(unix))]
        return info.is_file();
    };
    ensure!(
        named.is_file() && alone(&named) && (1..=64 * 1024).contains(&named.len()),
        "Invalid product illustration file"
    );
    let opened = fs::File::open(file).map_err(failed)?;
    // The name can change between the two calls. The opened file decides.
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let info = opened.metadata()?;
        ensure!(
            (info.dev(), info.ino()) == (named.dev(), named.ino()),
            "Invalid product illustration file"
        );
    }
    let mut data = Vec::new();
    opened.take(named.len() + 1).read_to_end(&mut data)?;
    ensure!(
        data.len() as u64 == named.len(),
        "Incomplete product illustration"
    );
    Ok(data)
}

pub(crate) fn products() -> Result<Vec<Product>> {
    ["tea.svg", "rice.svg"]
        .into_iter()
        .map(|name| {
            let data = read_image(
                &repository()
                    .join("examples/locale-products/public")
                    .join(name),
            )?;
            Ok(Product {
                source: format!("/{name}"),
                asset: format!("asset-{}.svg", files::hex(&data)),
                data,
            })
        })
        .collect()
}

fn product<'a>(approved: &'a [Product], props: &Value) -> Option<&'a Product> {
    let source = &props["src"];
    approved
        .iter()
        .find(|p| source["kind"] == "literal" && source["value"] == *p.source)
}

fn names_asset(props: &Value, product: &Product) -> bool {
    props["assetSrc"]["kind"] == "literal" && props["assetSrc"]["value"] == *product.asset
}

fn project(value: &mut Value, approved: &[Product], found: &mut Vec<Value>) -> Result {
    if value["kind"] == "element"
        && value["tag"] == "img"
        && value["props"].get("assetSrc").is_some()
    {
        if let Some(product) = product(approved, &value["props"]) {
            ensure!(
                names_asset(&value["props"], product),
                "Conflicting approved image reference"
            );
        } else {
            if let Some(props) = value["props"].as_object_mut() {
                props.remove("assetSrc");
            }
            found.push(diagnostic(
                "archive-image-unavailable",
                "Image unavailable because this archive does not ship the asset.",
                value.get("location"),
            ));
        }
    }
    match value {
        Value::Array(items) => {
            for item in items {
                project(item, approved, found)?;
            }
        }
        Value::Object(fields) => {
            for field in fields.values_mut() {
                project(field, approved, found)?;
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
    Ok(())
}

/// CLI archives can contain private image bytes. Only the product export also verifies and ships
/// the reviewed siblings in [`stage_products`].
pub(crate) fn project_images(model: &mut Value, with_products: bool) -> Result {
    let approved = if with_products {
        products()?
    } else {
        Vec::new()
    };
    let mut found = Vec::new();
    if let Some(components) = model.get_mut("components") {
        project(components, &approved, &mut found)?;
    }
    diagnose(model, found);
    Ok(())
}

fn references(
    value: &Value,
    file: &str,
    approved: &[Product],
    seen: &mut BTreeSet<String>,
) -> Result {
    let props = &value["props"];
    if props.get("assetSrc").is_some() {
        let product = product(approved, props)
            .filter(|product| {
                value["kind"] == "element" && value["tag"] == "img" && names_asset(props, product)
            })
            .ok_or_else(|| format!("Unexpected product image reference in {file}"))?;
        seen.insert(product.asset.clone());
    }
    match value {
        Value::Array(items) => {
            for item in items {
                references(item, file, approved, seen)?;
            }
        }
        Value::Object(fields) => {
            for field in fields.values() {
                references(field, file, approved, seen)?;
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
    Ok(())
}

pub(crate) fn stage_products(run: &Path, destination: &Path) -> Result {
    let approved = products()?;
    for file in ["expanded-model.json", "expanded-model-1440x920.json"] {
        let mut seen = BTreeSet::new();
        let model: Value = files::json(&destination.join(file))?;
        references(&model, file, &approved, &mut seen)?;
        ensure!(
            seen.len() == approved.len(),
            "Missing product image reference in {file}"
        );
    }
    for Product { asset, data, .. } in &approved {
        ensure!(
            read_image(&run.join(asset))? == *data,
            "Product illustration digest mismatch"
        );
        ensure!(
            fs::symlink_metadata(destination.join(asset)).is_err(),
            "Product image destination already exists"
        );
    }
    for Product { asset, data, .. } in &approved {
        use std::io::Write;
        fs::File::create_new(destination.join(asset))?.write_all(data)?;
    }
    Ok(())
}

/// Regression evidence for the pinned admin fixture. Only inspects the root that GPUI loads, since
/// the static slots also contain every integration name.
pub(crate) fn check_apps(model: &Value, name: &str) -> Result {
    fn visit<'a>(node: &'a Value, texts: &mut Vec<&'a str>, filters: &mut Vec<&'a str>) {
        if node["props"]["role"]["value"] == "combobox" {
            filters.push(text(&node["props"]["aria-expanded"], "value"));
        }
        for part in rows(&node["parts"]) {
            if part["kind"] == "literal" {
                texts.push(text(part, "value"));
            }
        }
        for child in rows(&node["children"]) {
            visit(child, texts, filters);
        }
    }
    let screens = rows(&model["screens"]);
    ensure!(
        screens.len() == 12,
        "{name}: {} of 12 screens",
        screens.len()
    );
    let root = |screen: &Value| {
        rows(&model["components"])
            .iter()
            .find(|c| c["id"] == screen["component"])
            .map(|c| &c["root"])
    };
    for screen in screens {
        ensure!(
            root(screen)
                .is_some_and(|r| text(&r["location"], "file").starts_with("browserless-dom-")),
            "{name} static fallback {}",
            text(screen, "route")
        );
    }
    let apps = screens
        .iter()
        .find(|s| s["route"] == "/apps")
        .and_then(root)
        .ok_or_else(|| format!("{name} missing /apps"))?;
    let (mut texts, mut filters) = (Vec::new(), Vec::new());
    visit(apps, &mut texts, &mut filters);
    ensure!(
        filters == ["false", "false"],
        "{name} /apps filters {filters:?}"
    );
    ensure!(
        texts.contains(&"Here's a list of your apps for the integration!"),
        "{name} /apps intro"
    );
    ensure!(
        texts
            .iter()
            .filter(|t| matches!(**t, "Connect" | "Connected"))
            .count()
            == 15,
        "{name} /apps integrations"
    );
    Ok(())
}
