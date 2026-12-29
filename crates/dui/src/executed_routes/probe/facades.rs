//! Bind the probe plan to modules resolved by the project's Node installation.
use serde_json::{Value, json};
use std::path::{Component, Path, PathBuf};

fn installed<'a>(paths: &'a Value, key: &str) -> Result<Option<&'a str>, String> {
    match paths.get(key) {
        Some(Value::Null) => Ok(None),
        Some(Value::String(path)) if Path::new(path).is_absolute() && !path.contains('\0') => {
            Ok(Some(path))
        }
        _ => Err(format!(
            "expected an absolute path or null for route probe {key}"
        )),
    }
}

fn bundle_specifier(path: &str) -> String {
    // Normalize native components before replacing literal backslashes, as in Vite's host.
    let mut normalized = PathBuf::new();
    for component in Path::new(path).components() {
        if component == Component::ParentDir {
            normalized.pop();
        } else {
            normalized.push(component);
        }
    }
    normalized.to_string_lossy().replace('\\', "/")
}

fn exact_pattern(name: &str) -> String {
    let mut pattern = String::from("^");
    for ch in name.chars() {
        if r".*+?^${}()|[]\".contains(ch) {
            pattern.push('\\');
        }
        pattern.push(ch);
    }
    pattern.push('$');
    pattern
}

fn facade(
    directory: &Path,
    filename: &str,
    module: &str,
    bindings: &str,
    body: &str,
) -> Result<String, String> {
    let file = directory.join(filename);
    let path = file
        .to_str()
        .ok_or("route probe facade path is not UTF-8")?;
    let id = json!(bundle_specifier(module));
    let source = format!("import {bindings} from {id};\nexport * from {id};\n{body}");
    std::fs::write(&file, source).map_err(|error| format!("writing {path}: {error}"))?;
    Ok(path.to_owned())
}

pub(super) fn prepare(directory: &Path, config: &Value, paths: &Value) -> Result<Value, String> {
    let router = installed(paths, "router")?;
    let react = installed(paths, "react")?;
    let client = installed(paths, "client")?;
    let directory = std::path::absolute(directory).map_err(|error| error.to_string())?;
    let spec = &config["router"];
    let field = |key: &str| {
        spec[key]
            .as_str()
            .ok_or_else(|| format!("missing route probe router.{key}"))
    };
    let mut files = std::collections::BTreeMap::new();
    // Updating a JS Map entry keeps its original position, even for overlapping packages.
    let mut order = Vec::new();
    let mut bind = |name: &str, file: &str| {
        if files.insert(name.to_owned(), file.to_owned()).is_none() {
            order.push(name.to_owned());
        }
    };
    if let Some(module) = router {
        let packages = spec["packages"]
            .as_array()
            .ok_or("missing route probe router.packages")?;
        let file = facade(
            &directory,
            "facade-router.mjs",
            module,
            "* as ns",
            field("wrapper")?,
        )?;
        for package in packages {
            bind(
                package.as_str().ok_or("invalid route probe package")?,
                &file,
            );
        }
    }
    if let Some(module) = react {
        let file = facade(
            &directory,
            "facade-react.mjs",
            module,
            "original, * as ns",
            field("react")?,
        )?;
        bind(field("runtimePackage")?, &file);
    }
    if let Some(file) = client {
        bind(field("domClientPackage")?, file);
    }
    let aliases: Vec<_> = order
        .iter()
        .map(|name| {
            let path = &files[name];
            json!({"pattern":exact_pattern(name),"replacement":bundle_specifier(path)})
        })
        .collect();
    Ok(json!({"files":files,"aliases":aliases}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> Value {
        json!({"router":{
            "packages":["z.router","a/router","z.router"],
            "runtimePackage":"react","domClientPackage":"react-dom/client",
            "wrapper":"router body","react":"react body"
        }})
    }

    #[test]
    fn binds_installed_modules_in_plan_order() {
        let dir = tempfile::tempdir().expect("scratch");
        let root = dir.path();
        let router = root.join("old/../a\"b.js");
        let react = root.join("react.js");
        let client = root.join(r"dom\client.js");
        let data = prepare(
            root,
            &config(),
            &json!({"router":router,"react":react,"client":client}),
        )
        .expect("bindings");
        let router_file = root.join("facade-router.mjs");
        let react_file = root.join("facade-react.mjs");
        assert_eq!(
            data["files"],
            json!({"z.router":router_file,"a/router":router_file,"react":react_file,"react-dom/client":client})
        );
        let slash = |p: &Path| p.to_string_lossy().replace('\\', "/");
        assert_eq!(
            data["aliases"],
            json!([
                {"pattern":r"^z\.router$","replacement":slash(&router_file)},
                {"pattern":"^a/router$","replacement":slash(&router_file)},
                {"pattern":"^react$","replacement":slash(&react_file)},
                {"pattern":"^react-dom/client$","replacement":slash(&root.join("dom/client.js"))}
            ])
        );
        let id = json!(slash(&root.join("a\"b.js")));
        assert_eq!(
            std::fs::read_to_string(router_file).expect("router"),
            format!("import * as ns from {id};\nexport * from {id};\nrouter body")
        );
        let id = json!(slash(&react));
        assert_eq!(
            std::fs::read_to_string(react_file).expect("react"),
            format!("import original, * as ns from {id};\nexport * from {id};\nreact body")
        );
    }

    #[test]
    fn absent_modules_leave_scratch_empty() {
        let dir = tempfile::tempdir().expect("scratch");
        let paths = json!({"router":null,"react":null,"client":null});
        assert_eq!(
            prepare(dir.path(), &config(), &paths).expect("empty"),
            json!({"files":{},"aliases":[]})
        );
        assert_eq!(dir.path().read_dir().expect("scratch").count(), 0);
    }

    #[test]
    fn rejects_malformed_resolution_before_writing() {
        let dir = tempfile::tempdir().expect("scratch");
        let mut paths = json!({"router":dir.path().join("router.js"),"react":null});
        assert!(prepare(dir.path(), &config(), &paths).is_err());
        for bad in [
            json!(false),
            json!(""),
            json!("relative.js"),
            json!(format!("{}\0", dir.path().display())),
        ] {
            paths["client"] = bad;
            assert!(prepare(dir.path(), &config(), &paths).is_err());
        }
        assert_eq!(dir.path().read_dir().expect("scratch").count(), 0);
    }

    #[test]
    fn quotes_only_regexp_constructor_metacharacters() {
        assert_eq!(
            exact_pattern(r"@a/b-.*+?^${}()|[]\"),
            r"^@a/b-\.\*\+\?\^\$\{\}\(\)\|\[\]\\$"
        );
    }
}
