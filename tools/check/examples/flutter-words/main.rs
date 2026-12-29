//! cargo run --locked -p dui-check --example flutter-words -- SDK [--write]
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap, env, error::Error, fs, path::Path, process::ExitCode, sync::LazyLock,
};

mod dates;
#[cfg(test)]
mod tests;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Words = BTreeMap<String, Value>;
type Languages = BTreeMap<String, Language>;

const TABLE: &str = "rules/input/flutter-words.v1.json";
const SOURCE: &str = "packages/flutter_localizations/lib/src/l10n";
const DATES: &str = "generated_date_localizations.dart";
const DEFAULTS: [(&str, &str); 3] = [
    ("material", "material/material_localizations.dart"),
    ("cupertino", "cupertino/localizations.dart"),
    ("widgets", "widgets/localizations.dart"),
];
// The v1 description is part of the byte-for-byte SDK check, including its historical attribution.
const DESCRIPTION: &str = "The words that Flutter's own controls write, by language and by the library that has them (`material`, `cupertino`, `widgets`), and how it writes the parts of a date (`dates`): the letters of the weekdays from Sunday on, the months in a date and by themselves, the digit zero, and what stands around the number of a day and a year. A region has only the words that differ from those of its language, and a language only those that differ from English. Written by scripts/platforms/flutter-words.mjs.";

#[derive(Default, Serialize)]
struct Language {
    #[serde(flatten)]
    libraries: BTreeMap<String, Words>,
    #[serde(skip_serializing_if = "Option::is_none")]
    dates: Option<dates::Dates>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Version {
    framework_revision: String,
    flutter_version: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Header {
    schema_version: u8,
    description: &'static str,
    source: Source,
}

#[derive(Serialize)]
struct Source {
    url: String,
    version: String,
    license: &'static str,
    files: usize,
    sha256: String,
}

fn visible(label: &str) -> bool {
    static EXCLUDED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"^@|Hint$|Announcement$|(?i:semantic)|",
            r"^(alertDialog|bottomSheet|clearButton|currentDate|dialog|drawer|menuBarMenu|",
            r"menuDismiss|modalBarrierDismiss|popupMenu|scrim|selectedDate|signedIn|tab|",
            r"showAccounts|hideAccounts)Label$|",
            r"^(reorderItem|remainingTextFieldCharacterCount|radioButton)|",
            r"^(dateSeparator|unspecifiedDate|scriptCategory)$"
        ))
        .expect("visible label filter")
    });
    !EXCLUDED.is_match(label)
}

fn words_in(files: &BTreeMap<String, String>) -> Result<Languages> {
    let arb = Regex::new(r"^(material|cupertino|widgets)_([a-zA-Z0-9_]+)\.arb$")?;
    let mut languages = Languages::new();
    for (name, text) in files {
        let Some(parts) = arb.captures(name) else {
            continue;
        };
        let mut words: Words =
            serde_json::from_str(text).map_err(|error| format!("{name}: {error}"))?;
        words.retain(|label, _| visible(label));
        if !words.is_empty() {
            languages
                .entry(parts[2].to_owned())
                .or_default()
                .libraries
                .insert(parts[1].to_owned(), words);
        }
    }
    dates::attach(
        files.get(DATES).ok_or_else(|| format!("Missing {DATES}"))?,
        &mut languages,
    )?;
    Ok(languages)
}

// A region inherits first from its language, then from English. Keep every
// plural form, even when its text happens to match an inherited word.
fn sparse(languages: &mut Languages) {
    let counted = ["Zero", "One", "Two", "Few", "Many", "Other"];
    let mut pending = std::mem::take(languages);
    // Regions sort after their base, so the full base remains available.
    while let Some((name, mut language)) = pending.pop_last() {
        if name != "en" {
            let base = name.split_once('_').and_then(|(root, _)| pending.get(root));
            let english = pending.get("en").or_else(|| languages.get("en"));
            language.libraries.retain(|library, words| {
                let parent = base.and_then(|lang| lang.libraries.get(library));
                let fallback = english.and_then(|lang| lang.libraries.get(library));
                words.retain(|label, word| {
                    counted.iter().any(|suffix| label.ends_with(suffix))
                        || parent
                            .and_then(|p| p.get(label))
                            .or_else(|| fallback.and_then(|p| p.get(label)))
                            != Some(word)
                });
                !words.is_empty()
            });
        }
        languages.insert(name, language);
    }
}

fn differing_defaults(library: &str, text: &str, english: &Words) -> Result<Vec<String>> {
    let class = Regex::new(r"(?ms)^class Default\w+Localizations implements (.*?)^\}")?;
    let body = class
        .captures(text)
        .and_then(|c| c.get(1))
        .map_or("", |m| m.as_str());
    let getter = Regex::new(r"String get (\w+) =>\s*'((?:[^'\\]|\\.)*)';")?;
    let mut getters = getter.captures_iter(body).peekable();
    if getters.peek().is_none() {
        return Err(format!("No words of the usual localizations of {library}").into());
    }
    let mut differing = Vec::new();
    for item in getters {
        let label = &item[1];
        let word = dates::decode(&item[2])?;
        if visible(label) && english.get(label).and_then(Value::as_str) != Some(&word) {
            differing.push(format!("{library}.{label}"));
        }
    }
    Ok(differing)
}

fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()).into())
}

fn generate(sdk: &Path) -> Result<String> {
    let folder = sdk.join(SOURCE);
    let mut files = BTreeMap::new();
    for entry in fs::read_dir(&folder)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(".arb") || name == DATES {
            files.insert(name, read(&entry.path())?);
        }
    }
    let mut digest = Sha256::new();
    for (name, text) in &files {
        digest.update(name);
        digest.update(b"\n");
        digest.update(text);
    }
    let version: Version =
        serde_json::from_str(&read(&sdk.join("bin/cache/flutter.version.json"))?)?;
    let mut languages = words_in(&files)?;
    sparse(&mut languages);
    let english = languages.get("en").ok_or("Missing English localizations")?;
    let mut differing = Vec::new();
    for (library, name) in DEFAULTS {
        let text = read(&sdk.join("packages/flutter/lib/src").join(name))?;
        let words = english
            .libraries
            .get(library)
            .ok_or_else(|| format!("Missing English {library} localizations"))?;
        differing.extend(differing_defaults(library, &text, words)?);
    }
    if !differing.is_empty() {
        return Err(format!(
            "The usual localizations have other words than the table: {}",
            differing.join(", ")
        )
        .into());
    }
    let header = Header {
        schema_version: 1,
        description: DESCRIPTION,
        source: Source {
            url: format!(
                "https://github.com/flutter/flutter/tree/{}/{SOURCE}",
                version.framework_revision
            ),
            version: version.flutter_version,
            license: "BSD-3-Clause",
            files: files.len(),
            sha256: format!("{:x}", digest.finalize()),
        },
    };
    // Keep each language on one line for SDK update diffs.
    let mut output = serde_json::to_string_pretty(&header)?;
    output.truncate(output.len() - 2);
    output.push_str(",\n  \"languages\": {\n");
    for (index, (name, language)) in languages.iter().enumerate() {
        if index != 0 {
            output.push_str(",\n");
        }
        output.push_str(&format!(
            "    \"{name}\": {}",
            serde_json::to_string(language)?
        ));
    }
    output.push_str("\n  }\n}\n");
    Ok(output)
}

fn run(sdk: &Path, table: &Path, write: bool) -> Result<()> {
    let output = generate(sdk)?;
    if write {
        fs::write(table, output)?;
    } else if read(table)? != output {
        return Err(format!("{TABLE} is not what the SDK says: run with --write").into());
    }
    Ok(())
}

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let Some(sdk) = args.next() else {
        eprintln!("Usage: flutter-words SDK [--write]");
        return ExitCode::FAILURE;
    };
    let table = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(TABLE);
    if let Err(error) = run(
        Path::new(&sdk),
        &table,
        args.next().is_some_and(|mode| mode == "--write"),
    ) {
        eprintln!("{error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
