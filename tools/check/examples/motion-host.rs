//! Offline native motion recordings. Node callers supply live fixture rows on stdin.
//! Run from the workspace root with cargo run --locked -p dui-check --example motion-host -- samples compose flutter.
//! `record NAME` runs one of the small Apple recorders in motion/recorders.rs.
use serde::Deserialize;
use serde_json::value::RawValue;
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

#[path = "motion/apple.rs"]
mod apple;
#[path = "viewer-evidence/json.rs"]
#[expect(
    dead_code,
    reason = "viewer-evidence uses all of it; a recorder reads and prints values"
)]
mod json;
#[path = "motion/recorders.rs"]
mod recorders;
#[path = "motion/samples.rs"]
mod samples;

type Error = Box<dyn std::error::Error + Send + Sync>;
type Result<T, E = Error> = std::result::Result<T, E>;
type Raw = Box<RawValue>;

// Fixture diffs rely on the host's insertion order. Preserve raw rows through
// sharding and formatting, including objects inside each measurement.
#[derive(Default)]
struct Fields(Vec<(String, Raw)>);
impl serde::Serialize for Fields {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        serializer.collect_map(self.0.iter().map(|(key, value)| (key, value)))
    }
}
impl<'de> Deserialize<'de> for Fields {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct Object;
        impl<'de> serde::de::Visitor<'de> for Object {
            type Value = Fields;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a motion fixture object")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<Fields, A::Error> {
                let mut fields = Fields::default();
                while let Some((name, value)) = map.next_entry()? {
                    fields.set(name, value);
                }
                Ok(fields)
            }
        }
        d.deserialize_map(Object)
    }
}
impl Fields {
    fn set(&mut self, name: String, value: Raw) {
        if let Some((_, old)) = self.0.iter_mut().find(|(k, _)| *k == name) {
            *old = value;
        } else {
            self.0.push((name, value));
        }
    }
}

fn run(cmd: &mut Command) -> Result<()> {
    let status = cmd.stdin(Stdio::null()).status()?;
    if !status.success() {
        return Err(format!("{:?} exited with {status}", cmd.get_program()).into());
    }
    Ok(())
}
fn main() -> Result<()> {
    let root = env::current_dir()?;
    let mut args = env::args().skip(1);
    match args.next().as_deref() {
        Some("samples") => samples::record(&root, args),
        Some("record") => recorders::record(&root, &args.collect::<Vec<_>>()),
        Some(op @ ("sources" | "clock" | "show" | "write")) => {
            apple::request(&root, op, io::stdin().lock())
        }
        _ => Err("expected samples, record, sources, clock, show or write".into()),
    }
}
