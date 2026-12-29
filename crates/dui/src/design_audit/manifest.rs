//! Resolve every trusted project input before starting the first plugin.
use serde_json::{Value, json};
use std::{
    fs,
    path::{Component, Path, PathBuf},
};

pub(super) struct Plugin {
    pub name: String,
    pub path: PathBuf,
}

pub(super) struct Config {
    pub root: PathBuf,
    pub plugins: Vec<Plugin>,
    pub spec: Value,
}

fn text(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
}

pub(super) fn read_json(path: &Path) -> Result<Value, String> {
    serde_json::from_str(&text(path)?).map_err(|error| format!("{}: {error}", path.display()))
}

fn project_file(root: &Path, input: &Value) -> Result<Plugin, String> {
    let name = input
        .as_str()
        .filter(|s| !s.is_empty() && Path::new(s).is_relative())
        .ok_or("expected a project-relative file path")?;
    // Resolve dot segments before following symlinks, just like the
    // project-relative paths in the original plugin contract.
    let mut path = root.to_owned();
    for part in Path::new(name).components() {
        match part {
            Component::CurDir => {}
            Component::Normal(part) => path.push(part),
            Component::ParentDir => {
                path.pop();
            }
            Component::RootDir | Component::Prefix(_) => {
                return Err("expected a project-relative file path".into());
            }
        }
    }
    let path = path
        .canonicalize()
        .map_err(|error| format!("{name}: {error}"))?;
    if !path.starts_with(root) || !path.is_file() {
        return Err(format!(
            "expected a file inside the manifest directory: {name}"
        ));
    }
    Ok(Plugin {
        name: name.to_owned(),
        path,
    })
}

pub(super) fn load(path: &Path) -> Result<Config, String> {
    let path = path
        .canonicalize()
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let root = path.parent().ok_or("expected a manifest file")?;
    let manifest = read_json(&path)?;
    let plugins = manifest["plugins"]
        .as_array()
        .filter(|plugins| !plugins.is_empty())
        .ok_or("design audit requires a non-empty plugins array")?
        .iter()
        .map(|name| project_file(root, name))
        .collect::<Result<Vec<_>, _>>()?;
    let spec = project_file(root, &manifest["designSpec"])?;
    let content = if spec.name.ends_with(".json") {
        read_json(&spec.path)?
    } else {
        Value::String(text(&spec.path)?)
    };
    Ok(Config {
        root: root.to_owned(),
        plugins,
        spec: json!({"path": spec.name, "content": content}),
    })
}
