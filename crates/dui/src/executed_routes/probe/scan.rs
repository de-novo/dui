//! One native helper runs under the Vite process budget. All paths and literal
//! module imports stay here. The JS host supplies only resolved names and locale order.
use super::{
    facades,
    inputs::{self, Registration},
    registration,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{
    fs::File,
    io::{BufReader, BufWriter, Read, Write},
    path::{Path, PathBuf},
};

const MAX_INPUT: u64 = 8 << 20;
const MAX_PLAN: u64 = 32 << 20;

#[derive(Deserialize)]
#[serde(
    tag = "op",
    content = "data",
    rename_all = "lowercase",
    deny_unknown_fields
)]
enum Operation {
    Bindings(Value),
    Discover(PathBuf),
    Register(Vec<usize>),
}

fn read<T: DeserializeOwned>(data: impl Read, limit: u64) -> Result<T, String> {
    let mut reader = BufReader::new(data).take(limit + 1);
    let value = serde_json::from_reader(&mut reader).map_err(|e| e.to_string())?;
    if reader.limit() == 0 {
        return Err("route probe input exceeds the read limit".into());
    }
    Ok(value)
}

fn plan() -> Result<Value, String> {
    read(
        File::open("probe-config.json").map_err(|e| e.to_string())?,
        MAX_PLAN,
    )
}

fn save(name: &str, value: impl Serialize) -> Result<(), String> {
    let file = File::create_new(name).map_err(|e| e.to_string())?;
    let mut reply = BufWriter::new(file);
    serde_json::to_writer(&mut reply, &value).map_err(|e| e.to_string())?;
    reply.flush().map_err(|e| e.to_string())
}

fn entry(plan: &Value, files: &[Registration], order: &[usize]) -> Result<(), String> {
    let source = registration::entry(plan, files, order)?;
    let mut file = tempfile::NamedTempFile::new_in(".").map_err(|e| e.to_string())?;
    file.write_all(source.as_bytes())
        .map_err(|e| e.to_string())?;
    file.persist("probe-entry.mjs").map_err(|e| e.to_string())?;
    Ok(())
}

// The first pass must not satisfy the completion check if the second emits
// nothing. Move only the original, private build directory, leaving a fresh
// directory at the same path for plugins that use outDir during resolution.
fn separate_passes(root: &Path, plan: &Value) -> Result<(), String> {
    let output = root.join("artifact");
    let first = root.join("discovery");
    let configured = plan
        .pointer("/vite/build/outDir")
        .and_then(Value::as_str)
        .ok_or("missing route output path")?;
    let path = Path::new(configured);
    if output.is_symlink()
        || !output.is_dir()
        || first.is_symlink()
        || first.exists()
        || !path.is_absolute()
        || path.canonicalize().map_err(|e| e.to_string())?
            != output.canonicalize().map_err(|e| e.to_string())?
    {
        return Err("expected a private route output directory".into());
    }
    std::fs::rename(&output, first).map_err(|e| e.to_string())?;
    std::fs::create_dir(output).map_err(|e| e.to_string())
}

pub(super) fn run(data: impl Read) -> Result<(), String> {
    match read(data, MAX_INPUT)? {
        Operation::Bindings(paths) => {
            let plan = plan()?;
            let aliases = facades::prepare(Path::new("."), &plan, &paths)?;
            entry(&plan, &[], &[])?;
            save("bindings.json", aliases)
        }
        Operation::Discover(root) => {
            let files = inputs::registrations(&root, Path::new("artifact"))?;
            save("registrations.json", &files)?;
            save("labels.json", registration::labels(&files))
        }
        Operation::Register(order) => {
            let file = File::open("registrations.json").map_err(|e| e.to_string())?;
            let files: Vec<Registration> = read(file, MAX_INPUT)?;
            let plan = plan()?;
            entry(&plan, &files, &order)?;
            separate_passes(Path::new("."), &plan)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_builds_use_the_same_output_path_without_sharing_results()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let output = dir.path().join("artifact");
        std::fs::create_dir(&output)?;
        let first = output.join("probe-entry.js");
        std::fs::write(&first, "first pass")?;
        let wrong = serde_json::json!({"vite":{"build":{"outDir":dir.path()}}});
        assert!(separate_passes(dir.path(), &wrong).is_err());
        assert!(first.exists());
        let plan = serde_json::json!({"vite":{"build":{"outDir":output}}});
        separate_passes(dir.path(), &plan)?;
        assert!(output.is_dir());
        assert!(!first.exists());
        assert_eq!(
            std::fs::read_to_string(dir.path().join("discovery/probe-entry.js"))?,
            "first pass"
        );
        std::fs::write(&first, "second pass")?;
        assert!(separate_passes(dir.path(), &plan).is_err());
        assert_eq!(std::fs::read_to_string(first)?, "second pass");
        Ok(())
    }

    #[test]
    fn command_has_one_complete_bounded_document() {
        let valid = br#"{"op":"register","data":[1,0]}"#;
        assert!(read::<Operation>(&valid[..], valid.len() as u64).is_ok());
        assert!(read::<Operation>(&valid[..], valid.len() as u64 - 1).is_err());
        let extra = [valid.as_slice(), b" "].concat();
        assert!(read::<Operation>(&extra[..], valid.len() as u64).is_err());
        for data in [
            r#"{"op":"discover","data":false}"#,
            r#"{"op":"other","data":[]}"#,
            r#"{"op":"register","data":[-1]}"#,
            r#"{"op":"bindings","data":{},"out":"file"}"#,
        ] {
            assert!(read::<Operation>(data.as_bytes(), MAX_INPUT).is_err());
        }
    }
}
