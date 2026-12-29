//! Every case of the scripts these commands replaced, over shared data and temporary files.
mod archive;
mod cache;
mod causes;
mod collection;
mod coverage;
mod layout;
mod load;
mod measure;
mod readiness;
mod release;
mod report;
mod screens;

use crate::{
    Result,
    assess::{Context, assess},
    files::{absolute, join},
    json::{self, Json, obj},
    plan::{Case, plan},
};
use std::{
    collections::BTreeSet,
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};

/// In test data, a field with this value was never recorded.
const ABSENT: &str = "$absent";

fn data(text: &str) -> Result<Json> {
    json::parse(text.as_bytes()).map_err(|error| format!("{error}: {text}").into())
}

/// Copy an object, replacing its fields with those of `patch`.
fn with(base: &Json, patch: &str) -> Result<Json> {
    let mut merged = base.clone();
    for (key, value) in data(patch)?.entries() {
        let absent = value.is(ABSENT);
        merged.set(
            key.as_str(),
            if absent { Json::Undef } else { value.clone() },
        );
    }
    Ok(merged)
}

/// Replace the value at a dotted path. An unrecorded value removes the field.
fn put(target: &mut Json, path: &str, value: impl Into<Json>) {
    let (key, rest) = path
        .split_once('.')
        .map_or((path, None), |(key, rest)| (key, Some(rest)));
    match (target, rest) {
        (Json::Arr(items), rest) => {
            if let Some(item) = key
                .parse()
                .ok()
                .and_then(|index: usize| items.get_mut(index))
            {
                match rest {
                    Some(rest) => put(item, rest, value),
                    None => *item = value.into(),
                }
            }
        }
        (target, None) => target.set(key, value),
        (target, Some(rest)) => {
            let mut inner = target[key].clone();
            put(&mut inner, rest, value);
            target.set(key, inner);
        }
    }
}

fn push(target: &mut Json, path: &str, value: impl Into<Json>) {
    let mut items = path
        .split('.')
        .fold(&*target, |value, key| {
            key.parse::<usize>()
                .map_or_else(|_| &value[key], |index| &value[index])
        })
        .items()
        .to_vec();
    items.push(value.into());
    put(target, path, items);
}

fn has(list: &Json, name: &str) -> bool {
    list.items().iter().any(|item| item.is(name))
}

/// The error text, or an empty string when there was none.
fn error<T>(result: Result<T>) -> String {
    result
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default()
}

#[track_caller]
fn fails<T>(result: Result<T>, expected: &str) {
    let error = error(result);
    assert!(
        !error.is_empty() && error.contains(expected),
        "expected {expected:?}, got {error:?}"
    );
}

struct Folder(tempfile::TempDir);

impl Folder {
    fn new() -> Result<Self> {
        Ok(Self(
            tempfile::Builder::new()
                .prefix("viewer-evidence-")
                .tempdir()?,
        ))
    }

    fn path(&self, name: &str) -> PathBuf {
        join(self.0.path(), name)
    }

    fn write(&self, name: &str, contents: impl AsRef<[u8]>) -> Result<PathBuf> {
        let path = self.path(name);
        fs::create_dir_all(crate::files::parent(&path))?;
        fs::write(&path, contents)?;
        Ok(path)
    }

    fn put(&self, name: &str, value: &Json) -> Result<PathBuf> {
        self.write(name, value.text())
    }

    /// An executable shell script. Another process writes it: a test that starts a child
    /// at the same moment would otherwise pass on the open file, and Linux refuses to run
    /// a file that is open for writing.
    fn script(&self, name: &str, body: &str) -> Result<PathBuf> {
        let source = self.write(
            &format!("{name}.source"),
            format!("#!/bin/sh\nset -eu\n{body}"),
        )?;
        let path = self.path(name);
        fs::set_permissions(&source, fs::Permissions::from_mode(0o755))?;
        let copied = Command::new("cp")
            .arg("-p")
            .arg(&source)
            .arg(&path)
            .status()?;
        assert!(copied.success());
        fs::remove_file(source)?;
        Ok(path)
    }
}

const ROUTE: &str = "/ko/start";
const START: &str = "https://dui.local/ko/start";

fn app() -> Json {
    obj! { "id" => "sample", "map" => "map.json", "language" => "en" }
}

fn page() -> Result<Json> {
    data(
        r#"{"id":"a","component":"root","route":"/ko/start","location":{"file":"src/a","line":1}}"#,
    )
}

fn cells() -> Result<Json> {
    data(r#"[{"path":"/ko/start","locale":"ko"}]"#)
}

/// The planned case that every replay below answers.
fn item() -> Result<Case> {
    let expected = data(
        r#"{"/ko/start":{"locale":"ko","heading":"시작","links":["/en/next"],"controls":["button"],"source":"src/a"}}"#,
    )?;
    let mut app = app();
    app.set("expect", expected);
    let cases = plan(&app, &[page()?], cells()?.items(), &[(390, 844)])?;
    cases.into_iter().next().ok_or_else(|| "No case".into())
}

fn expecting(expected: &str) -> Result<Case> {
    Ok(Case {
        expected: data(expected)?,
        ..item()?
    })
}

/// The runtime report of a complete, matching replay.
fn details() -> Result<Json> {
    data(
        r#"{
        "input":{"baseUrl":"https://dui.local/ko/start","width":390,"height":844,"root":"build"},
        "location":{"href":"https://dui.local/ko/start"},
        "settled":true,"completedWithoutFatalError":true,"settle":{"virtualTime":500},
        "timeStates":{"selection":null,"selectionError":null,"offered":[{"timeMs":500}],
          "bounds":{"maxStates":8,"horizonMs":10000},"capped":false,"beyondHorizon":false},
        "tree":{"kind":"element","tag":"html","attributes":{"lang":"ko"},"children":[
          {"tag":"h1","children":[{"kind":"text","value":"시작"}]},
          {"tag":"a","attributes":{"href":"../en/next"}},
          {"tag":"a","attributes":{"href":"https://other.invalid/en/next"}},
          {"tag":"button"}]},
        "network":{"answered":[],"failed":[],"pending":[]},
        "stylesheets":[],
        "measurementReads":{"count":0,"nonFiniteAnswers":{"count":0},"pendingResizes":0}}"#,
    )
}

fn raw(case: &Case, details: Json) -> Json {
    obj! {
        "job" => case.job.json(),
        "component" => "root",
        "status" => "executed",
        "expanded" => true,
        "unknownSheetCount" => 0.0,
        "details" => details,
    }
}

fn judge(case: &Case, raw: Option<&Json>, root: &str, app: Option<&Json>) -> Json {
    let paths = BTreeSet::from([ROUTE.to_owned(), "/en/next".to_owned()]);
    assess(
        case,
        raw,
        &Context {
            paths: &paths,
            root,
            app,
        },
    )
}

/// The assessment of a complete replay whose report has these changes.
fn row(patch: &str) -> Result<Json> {
    row_of(&item()?, patch)
}

fn row_of(case: &Case, patch: &str) -> Result<Json> {
    Ok(judge(
        case,
        Some(&raw(case, with(&details()?, patch)?)),
        "build",
        None,
    ))
}

/// The assessment of a replay with these top-level changes.
fn outcome(patch: &str) -> Result<Json> {
    let case = item()?;
    let raw = with(&raw(&case, details()?), patch)?;
    Ok(judge(&case, Some(&raw), "build", None))
}

fn model(screens: &[Json]) -> Json {
    obj! {
        "screens" => screens.to_vec(),
        "components" => vec![obj! { "id" => "root", "root" => obj! {} }],
    }
}

/// Compare with JSON text. The order of the fields does not matter.
#[track_caller]
fn same(actual: &Json, expected: &str) -> Result {
    let expected = data(expected)?;
    assert!(
        *actual == expected,
        "expected {}\n     got {}",
        expected.text(),
        actual.text()
    );
    Ok(())
}

#[test]
fn relative_paths_resolve_without_the_file() -> Result {
    let here = std::env::current_dir()?;
    assert_eq!(absolute("a/../b")?, here.join("b"));
    assert_eq!(join(Path::new("/a/b"), "../c"), Path::new("/a/c"));
    Ok(())
}
