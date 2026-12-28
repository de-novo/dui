//! Generate model fixtures and sample assertions without running a renderer.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
#[path = "macos_cells/alignment.rs"]
mod alignment;
#[path = "macos_cells/lengths.rs"]
mod lengths;
#[path = "macos_cells/model.rs"]
mod model;

use model::*;
use serde::{Deserialize, Serialize};
use std::{env, fs, path::Path};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;
const FIXTURES: &str = "adapters/render-macos/fixtures/cells";
const SCHEMA: &str = "schemas/source-model.v1.schema.json";
const VIEWPORTS: [(u32, u32); 2] = [(390, 844), (1440, 920)];

#[derive(Deserialize)]
struct Schema {
    #[serde(rename = "$defs")]
    definitions: Definitions,
}
#[derive(Deserialize)]
struct Definitions {
    #[serde(rename = "styleProperty")]
    property: Property,
}
#[derive(Deserialize)]
struct Property {
    #[serde(rename = "enum")]
    names: Vec<String>,
}

#[derive(Serialize)]
struct Manifest {
    count: usize,
    cells: Vec<Entry>,
}
#[derive(Serialize)]
struct Entry {
    cell: String,
    fixture: String,
    checks: Checks,
    mapping: String,
}
#[derive(Serialize)]
struct Checks {
    #[serde(rename = "390x844")]
    mobile: String,
    #[serde(rename = "1440x920")]
    desktop: String,
}
#[derive(Serialize)]
struct Assertion {
    width: u32,
    height: u32,
    samples: Vec<Sample>,
}

struct Case {
    cell: String,
    mapping: String,
    root: Element,
    samples: [Vec<Sample>; 2],
}

impl Case {
    fn fixed(
        cell: String,
        mapping: impl Into<String>,
        root: Element,
        samples: Vec<Sample>,
    ) -> Self {
        Self {
            cell,
            mapping: mapping.into(),
            root,
            samples: [samples.clone(), samples],
        }
    }
}

fn cases(names: Vec<String>) -> Result<Vec<Case>> {
    let mut cases = lengths::cases()?;
    alignment::append(&mut cases);
    for property in names {
        let mut style = vec![decl(
            &property,
            Value::Unresolved {
                text: format!("{property}: unresolved fixture"),
                reason: "cell fixture",
            },
        )];
        style.extend(margins());
        let child = element("child", rect(80, 30, RED), vec![]);
        cases.push(Case::fixed(format!("style.{property}=unresolved"),
            "adapter leaves the property unresolved and draws the required labelled placeholder instead of inventing a value",
            root(false,vec![],vec![element("target",style,vec![child])]),
            vec![sample(23,23,"#f4f4f4"),sample(10,10,WHITE)]));
    }
    let mut style = rect(80, 60, INK);
    style.extend(margins());
    cases.push(Case::fixed("style.background=color".into(),
        "adapter parses the sRGB color and maps it to the the macOS native renderer element background fill",
        root(true,vec![],vec![element("target",style,vec![])]),
        vec![sample(30,30,INK),sample(110,30,WHITE)]));
    Ok(cases)
}

fn write(path: &Path, value: impl Serialize) -> Result {
    let mut bytes = serde_json::to_vec_pretty(&value)?;
    bytes.push(b'\n');
    fs::write(path, bytes)?;
    Ok(())
}

fn generate(schema: &Path, dir: &Path) -> Result {
    let schema: Schema = serde_json::from_slice(&fs::read(schema)?)?;
    let cases = cases(schema.definitions.property.names)?;
    fs::create_dir_all(dir)?;
    if fs::read_dir(dir)?.next().is_some() {
        return Err(format!("expected an empty output directory: {}", dir.display()).into());
    }
    let mut cells = Vec::with_capacity(cases.len());
    for Case {
        cell,
        mapping,
        root,
        samples,
    } in cases
    {
        let name = cell.replace('=', "__").replace(':', "-").replace('/', "_");
        let file = format!("{name}.json");
        write(&dir.join(&file), model(root))?;
        let mut paths = [String::new(), String::new()];
        for ((path, (width, height)), samples) in paths.iter_mut().zip(VIEWPORTS).zip(samples) {
            let file = format!("{name}.{width}x{height}.assert.json");
            write(
                &dir.join(&file),
                Assertion {
                    width: width * 2,
                    height: height * 2,
                    samples,
                },
            )?;
            *path = format!("{FIXTURES}/{file}");
        }
        let [mobile, desktop] = paths;
        cells.push(Entry {
            cell,
            fixture: format!("{FIXTURES}/{file}"),
            checks: Checks { mobile, desktop },
            mapping,
        });
    }
    let count = cells.len();
    write(&dir.join("manifest.json"), Manifest { count, cells })?;
    println!("generated {count} cell fixtures");
    Ok(())
}

fn main() -> Result {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [dir] = args.as_slice() else {
        return Err("usage: macos-cells EMPTY_OUTPUT_DIR".into());
    };
    generate(Path::new(SCHEMA), Path::new(dir))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    #[test]
    fn all_families_match_the_original_generator() -> Result {
        let dir = env::temp_dir().join(format!("dui-macos-cells-{}", std::process::id()));
        fs::create_dir(&dir)?;
        let result = exercise(&dir);
        fs::remove_dir_all(&dir)?;
        result
    }

    fn exercise(dir: &Path) -> Result {
        let schema = dir.join("schema.json");
        let out = dir.join("cells");
        assert!(generate(&schema, &out).is_err());
        for invalid in ["{", "{}"] {
            fs::write(&schema, invalid)?;
            assert!(generate(&schema, &out).is_err());
            assert!(!out.exists());
        }
        fs::write(
            &schema,
            r#"{"$defs":{"styleProperty":{"enum":["testProperty","part/sub:type"]}}}"#,
        )?;
        generate(&schema, &out)?;
        assert!(generate(&schema, &out).is_err());
        let manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(out.join("manifest.json"))?)?;
        assert_eq!(manifest["count"], 582);
        assert_eq!(
            manifest["cells"][580]["fixture"],
            format!("{FIXTURES}/style.part_sub-type__unresolved.json")
        );
        // With the two-property schema above, e4dcf1f07 produced this digest
        // using LC_ALL=C sha256sum *.json | LC_ALL=C sort -k2 | sha256sum.
        let mut names = fs::read_dir(&out)?
            .map(|e| e.map(|e| e.file_name()))
            .collect::<std::io::Result<Vec<_>>>()?;
        names.sort();
        assert_eq!(names.len(), 1747);
        let mut hash = Sha256::new();
        for name in names {
            let digest = Sha256::digest(fs::read(out.join(&name))?);
            hash.update(format!("{digest:x}  {}\n", name.display()));
        }
        assert_eq!(
            format!("{:x}", hash.finalize()),
            "cafe8f13440ba602ed3cc7b1b884c550f9abb20e648ac817b29bf69a9837bc33"
        );
        Ok(())
    }

    #[test]
    fn percentage_spacing_uses_width_even_for_vertical_gaps() -> Result {
        let all = cases(vec![])?;
        let row = all
            .iter()
            .find(|case| case.cell == "style.rowGap=length:percent")
            .ok_or("missing row gap")?;
        assert_eq!(
            row.samples[0],
            vec![sample(22, 208, BLUE), sample(22, 204, WHITE)]
        );
        assert_eq!(
            row.samples[1],
            vec![sample(22, 628, BLUE), sample(22, 624, WHITE)]
        );
        Ok(())
    }

    #[test]
    fn auto_uses_parent_alignment_and_stretch_fills_the_cross_axis() -> Result {
        let mut all = vec![];
        alignment::append(&mut all);
        let get = |name: &str| {
            all.iter()
                .find(|c| c.cell == name)
                .map(|c| &c.samples[0])
                .ok_or("missing alignment")
        };
        assert_eq!(
            get("style.justifySelf=auto")?,
            get("style.justifyItems=center")?
        );
        assert_eq!(
            get("style.alignSelf=stretch")?,
            &vec![
                sample(50, 30, RED),
                sample(50, 80, RED),
                sample(50, 130, RED),
                sample(150, 80, GRAY)
            ]
        );
        Ok(())
    }
}
