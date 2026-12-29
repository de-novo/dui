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

pub(super) fn run(data: impl Read) -> Result<(), String> {
    match read(data, MAX_INPUT)? {
        Operation::Bindings(paths) => {
            let plan = plan()?;
            let aliases = facades::prepare(Path::new("."), &plan, &paths)?;
            entry(&plan, &[], &[])?;
            save("bindings.json", aliases)
        }
        Operation::Discover(root) => {
            let files = inputs::registrations(&root, Path::new("discovery"))?;
            save("registrations.json", &files)?;
            save("labels.json", registration::labels(&files))
        }
        Operation::Register(order) => {
            let file = File::open("registrations.json").map_err(|e| e.to_string())?;
            let files: Vec<Registration> = read(file, MAX_INPUT)?;
            entry(&plan()?, &files, &order)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
