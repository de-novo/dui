use super::{Cache, MATERIAL, Source};
use crate::Result;
use regex::Regex;
use serde::{Deserialize, Serialize, Serializer};
use std::collections::{BTreeMap, BTreeSet};

type Icons = BTreeMap<String, String>;

#[derive(Serialize, Default)]
pub(super) struct FontTable {
    #[serde(rename = "schemaVersion")]
    schema_version: u8,
    set: &'static str,
    sources: Vec<Source>,
    fonts: Vec<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    package: Option<&'static str>,
    styles: Vec<&'static str>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    axes: BTreeMap<&'static str, [i32; 2]>,
    #[serde(serialize_with = "ordered")]
    icons: Icons,
    #[serde(skip_serializing_if = "Option::is_none")]
    mirrored: Option<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    symbols: Icons,
}

// JavaScript object enumeration put array-index names before the sorted strings.
fn ordered<S: Serializer>(icons: &Icons, s: S) -> std::result::Result<S::Ok, S::Error> {
    let mut entries: Vec<_> = icons.iter().collect();
    entries.sort_by_key(|(name, _)| {
        name.parse::<u32>()
            .ok()
            .filter(|n| n.to_string() == **name)
            .unwrap_or(u32::MAX)
    });
    s.collect_map(entries)
}

fn combine(styles: &[Icons]) -> Icons {
    let names = styles
        .iter()
        .flat_map(|style| style.keys())
        .collect::<BTreeSet<_>>();
    names
        .into_iter()
        .map(|name| {
            let points: Vec<_> = styles
                .iter()
                .map(|s| s.get(name).map_or("-", String::as_str))
                .collect();
            let value = if points.iter().all(|&p| p == points[0]) {
                points[0].to_owned()
            } else {
                points.join(" ")
            };
            (name.clone(), value)
        })
        .collect()
}

fn dart(file: &str, text: &str, suffixes: &[&str]) -> Result<(Icons, String)> {
    let constant = Regex::new(
        r"static const IconData (\w+)\s*=\s*IconData\(\s*(0x[0-9a-fA-F]+|\d+)\s*,([^)]*)\)",
    )?;
    let turns = Regex::new(r"matchTextDirection:\s*true")?;
    let mut styles = vec![Icons::new(); suffixes.len()];
    let mut mirrored = BTreeSet::new();
    for row in constant.captures_iter(text) {
        let name = &row[1];
        let point: u32 = match row[2].strip_prefix("0x") {
            Some(hex) => u32::from_str_radix(hex, 16)?,
            None => row[2].parse()?,
        };
        let (index, base) = suffixes
            .iter()
            .enumerate()
            .skip(1)
            .find_map(|(i, suffix)| name.strip_suffix(suffix).map(|base| (i, base)))
            .unwrap_or((0, name));
        styles[index].insert(base.to_owned(), format!("{point:x}"));
        if turns.is_match(&row[3]) {
            mirrored.insert(name.to_owned());
        }
    }
    let count: usize = styles.iter().map(Icons::len).sum();
    let declared = text.matches("static const IconData ").count();
    if declared == 0 || count != declared {
        return Err(format!("{file}: read {count} of {declared} icons").into());
    }
    Ok((
        combine(&styles),
        mirrored.into_iter().collect::<Vec<_>>().join(" "),
    ))
}

pub(super) fn flutter(cache: &Cache, cupertino: bool) -> Result<FontTable> {
    let (file, path, suffixes): (_, _, &[&str]) = if cupertino {
        ("flutter-cupertino.dart", "cupertino/icons.dart", &[""])
    } else {
        (
            "flutter-material.dart",
            "material/icons.dart",
            &["", "_outlined", "_rounded", "_sharp"],
        )
    };
    let (source, text) = cache.flutter(file, path)?;
    let (icons, mirrored) = dart(file, &text, suffixes)?;
    Ok(FontTable {
        schema_version: 1,
        set: if cupertino {
            "cupertino-icons"
        } else {
            "material-icons"
        },
        sources: vec![source],
        fonts: if cupertino {
            vec!["CupertinoIcons"]
        } else {
            vec!["MaterialIcons"; 4]
        },
        package: cupertino.then_some("cupertino_icons"),
        styles: if cupertino {
            vec!["regular"]
        } else {
            vec!["filled", "outlined", "rounded", "sharp"]
        },
        icons,
        mirrored: Some(mirrored),
        ..Default::default()
    })
}

fn codepoints(text: &str) -> Icons {
    text.trim()
        .split('\n')
        .map(|line| {
            let mut fields = line.trim().split(' ');
            let name = fields.next().unwrap_or_default();
            let raw = fields.next().unwrap_or_default();
            // Keep parseInt's missing-value marker so --check reports a stale table.
            let digits = raw
                .trim_start_matches("0x")
                .split(|c: char| !c.is_ascii_hexdigit())
                .next()
                .unwrap_or_default();
            let value = u32::from_str_radix(digits, 16)
                .map_or_else(|_| "NaN".to_owned(), |n| format!("{n:x}"));
            (name.to_owned(), value)
        })
        .collect()
}

pub(super) fn material(cache: &Cache, symbols: bool) -> Result<FontTable> {
    let mut table = FontTable {
        schema_version: 1,
        ..Default::default()
    };
    let mut styles = Vec::new();
    if symbols {
        let (source,text) = cache.read("MaterialSymbolsOutlined.codepoints",
            format!("{MATERIAL}/variablefont/MaterialSymbolsOutlined%5BFILL,GRAD,opsz,wght%5D.codepoints"),"Apache-2.0")?;
        table.sources.push(source);
        table.set = "material-symbols";
        table.fonts = vec![
            "Material Symbols Outlined",
            "Material Symbols Rounded",
            "Material Symbols Sharp",
        ];
        table.styles = vec!["outlined", "rounded", "sharp"];
        table.axes = BTreeMap::from([
            ("FILL", [0, 1]),
            ("GRAD", [-50, 200]),
            ("opsz", [20, 48]),
            ("wght", [100, 700]),
        ]);
        styles.push(codepoints(&text));
    } else {
        for suffix in ["", "Outlined", "Round", "Sharp", "TwoTone"] {
            let (source, text) = cache.read(
                &format!("MaterialIcons{suffix}.codepoints"),
                format!("{MATERIAL}/font/MaterialIcons{suffix}-Regular.codepoints"),
                "Apache-2.0",
            )?;
            table.sources.push(source);
            styles.push(codepoints(&text));
        }
        table.set = "material-icons";
        table.fonts = vec![
            "Material Icons",
            "Material Icons Outlined",
            "Material Icons Round",
            "Material Icons Sharp",
            "Material Icons Two Tone",
        ];
        table.styles = vec!["filled", "outlined", "rounded", "sharp", "twotone"];
    }
    table.icons = combine(&styles);
    Ok(table)
}

pub(super) fn segoe(cache: &Cache) -> Result<FontTable> {
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Row {
        name: String,
        code: String,
    }
    let (gallery,json)=cache.read("winui-icons.json","https://raw.githubusercontent.com/microsoft/WinUI-Gallery/4b8855ba14c7c971feefae91abd5d2c86dfd9b5e/WinUIGallery/Samples/Iconography/IconsData.json".into(),"MIT")?;
    let (uno,cs)=cache.read("uno-Symbol.cs","https://raw.githubusercontent.com/unoplatform/uno/3107addd0b08042eea686c8b91adc329690fd5c0/src/Uno.UI/UI/Xaml/Controls/Symbol.cs".into(),"Apache-2.0")?;
    let rows: Vec<Row> = serde_json::from_str(&json)?;
    let mut symbols = Icons::new();
    for row in Regex::new(r"(?m)^\s*(\w+)\s*=\s*(\d+)")?.captures_iter(&cs) {
        symbols.insert(row[1].to_owned(), format!("{:x}", row[2].parse::<u32>()?));
    }
    Ok(FontTable {
        schema_version: 1,
        set: "segoe-fluent-icons",
        sources: vec![gallery, uno],
        fonts: vec!["Segoe Fluent Icons", "Segoe MDL2 Assets"],
        styles: vec!["regular"],
        icons: rows
            .into_iter()
            .map(|row| (row.name, row.code.to_lowercase()))
            .collect(),
        symbols,
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dart_styles_keep_missing_slots_and_mirrored_declaration_names() -> Result {
        let (icons, mirrored) = dart(
            "sample",
            "static const IconData a = IconData(15, fontFamily: f);
          static const IconData a_sharp = IconData(0xF, fontFamily: f);
          static const IconData b_sharp = IconData(0xAB, matchTextDirection: true);",
            &["", "_sharp"],
        )?;
        assert_eq!(icons["a"], "f");
        assert_eq!(icons["b"], "- ab");
        assert_eq!(mirrored, "b_sharp");
        Ok(())
    }

    #[test]
    fn reject_unread_or_duplicate_declarations() {
        let row = "static const IconData a = IconData(1, fontFamily: f);";
        for text in ["", "static const IconData b = unknown;", &row.repeat(2)] {
            assert!(dart("sample", text, &[""]).is_err());
        }
    }

    #[test]
    fn numeric_names_precede_lexical_names_and_invalid_points_remain_visible() -> Result {
        let table = FontTable {
            icons: codepoints("10k E951\n360 e577\n123 eb8d\n01 ff\nbroken"),
            ..Default::default()
        };
        assert!(serde_json::to_string(&table)?.contains(
            r#""icons":{"123":"eb8d","360":"e577","01":"ff","10k":"e951","broken":"NaN"}"#
        ));
        Ok(())
    }
}
