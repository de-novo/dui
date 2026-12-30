//! Counts the tests of the document worker on jsdom and on the DOM in Rust.
use crate::Result;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    fs::{self, File},
    path::Path,
    process::Command,
};

/// What a developer build prints when it starts a page.
pub const RUNS: &str = "a page runs on the Rust DOM";
const MISSING: &str = "the Rust DOM has no ";
/// The tests that started a page in the last recorded run. Fewer means that the count lost some,
/// not that the Rust DOM got better. Change it with the tests, and say why in the pull request.
const PAGES: usize = 606;

/// Runs the suites on one DOM after the other. Failing tests are a result, not an error.
pub fn run(folder: &Path) -> Result<String> {
    fs::create_dir_all(folder)?;
    let (jsdom, _) = log(folder, "jsdom.log", "0", &["--show-output"])?;
    let (rust, _) = log(folder, "rust.log", "1", &["--show-output"])?;
    let (table, pages) = table(&jsdom, &rust);
    if pages < PAGES {
        print!("{table}");
        return Err(format!("only {pages} tests start a page, and there were {PAGES}").into());
    }
    Ok(table)
}

/// Runs the tests of the document worker with these arguments. Answers what they and Cargo print,
/// and whether all went well.
pub fn log(folder: &Path, name: &str, switch: &str, arguments: &[&str]) -> Result<(String, bool)> {
    let file = folder.join(name);
    let out = File::create(&file)?;
    let status = Command::new(env!("CARGO"))
        .args(["test", "--locked", "-p", "dui-render-browserless"])
        .args(["--no-fail-fast", "--"])
        .args(arguments)
        .env("DUI_RUST_DOM", switch)
        .stderr(out.try_clone()?)
        .stdout(out)
        .status()?;
    Ok((fs::read_to_string(file)?, status.success()))
}

#[derive(Default, Debug, PartialEq)]
pub struct Test {
    pub passed: bool,
    pub output: String,
}

/// The suite that a line of Cargo starts.
fn suite(line: &str) -> Option<String> {
    let name = line.trim_start().strip_prefix("Running ")?;
    let name = name.trim_start_matches("unittests ");
    Some(name.split(' ').next().unwrap_or_default().to_owned())
}

/// The tests that the programs have, from a log of `--list --format terse`.
pub fn names(log: &str) -> BTreeSet<(String, String)> {
    let mut all = BTreeSet::new();
    let mut now = String::new();
    for line in log.lines() {
        if let Some(name) = suite(line) {
            now = name;
        } else if let Some(name) = line.strip_suffix(": test") {
            all.insert((now.clone(), name.to_owned()));
        }
    }
    all
}

/// The tests of a log that did not run because they are ignored.
pub fn ignored(log: &str) -> BTreeSet<(String, String)> {
    let mut all = BTreeSet::new();
    let mut now = String::new();
    for line in log.lines() {
        if let Some(name) = suite(line) {
            now = name;
        } else if let Some((name, "ignored")) =
            result(line).map(|(name, result)| (name, result.split(',').next().unwrap_or_default()))
        {
            all.insert((now.clone(), name.to_owned()));
        }
    }
    all
}

/// The name of a test and how it ended.
fn result(line: &str) -> Option<(&str, &str)> {
    let (name, result) = line.strip_prefix("test ")?.rsplit_once(" ... ")?;
    Some((name.strip_suffix(" - should panic").unwrap_or(name), result))
}

/// The tests of a log by suite and name. An ignored test is not among them.
pub fn tests(log: &str) -> BTreeMap<(String, String), Test> {
    let mut all: BTreeMap<_, Test> = BTreeMap::new();
    let (mut suite, mut open) = (String::new(), None);
    for line in log.lines() {
        if let Some(name) = self::suite(line) {
            suite = name;
            open = None;
        } else if let Some((name, result)) = result(line) {
            let passed = result == "ok";
            if passed || result == "FAILED" {
                let key = (suite.clone(), name.to_owned());
                all.entry(key).or_default().passed = passed;
            }
        } else if let Some(name) = line
            .strip_prefix("---- ")
            .and_then(|rest| rest.strip_suffix(" stdout ----"))
        {
            open = Some((suite.clone(), name.to_owned()));
        } else if let Some(test) = open.as_ref().and_then(|key| all.get_mut(key)) {
            test.output.push_str(line);
            test.output.push('\n');
        }
    }
    all
}

/// The APIs that a test needed and did not find, without the stack.
pub fn missing(output: &str) -> BTreeSet<&str> {
    let after = output.split(MISSING).skip(1);
    // A panic shows the message with its line ends written out.
    after
        .filter_map(|text| text.split(['\n', '\\']).next())
        .collect()
}

/// The report on two logs, and how many tests start a page.
pub fn table(jsdom: &str, rust: &str) -> (String, usize) {
    let (jsdom, rust) = (tests(jsdom), tests(rust));
    // A test that starts no page says nothing about a DOM. One that shares the page of another test
    // does not print that it runs, but it fails with it.
    let pages = rust.iter().filter_map(|(key, test)| {
        let before = jsdom.get(key)?.passed;
        let page = test.output.contains(RUNS) || before && !test.passed;
        page.then_some((key, test, before))
    });
    let (mut before, mut now, mut both) = (0, 0, 0);
    let mut all = 0;
    let mut names: BTreeMap<&str, usize> = BTreeMap::new();
    let mut only = Vec::new();
    for (key, test, passed_before) in pages {
        all += 1;
        let gone = missing(&test.output);
        // Some tests expect an error. A missing API is not the one that they mean.
        let passed = test.passed && gone.is_empty();
        before += usize::from(passed_before);
        now += usize::from(passed);
        both += usize::from(passed && passed_before);
        if passed && !passed_before {
            only.push(format!("{}: {}", key.0, key.1));
        }
        for name in gone {
            *names.entry(name).or_default() += 1;
        }
    }
    let mut out = format!(
        "{all} tests start a page. {} start none and are not counted.\n\
         jsdom: {before} passed, {} failed\n\
         Rust DOM: {now} passed, {} failed. {both} of them pass on both.\n",
        jsdom.len() - all,
        all - before,
        all - now,
    );
    let mut names: Vec<_> = names.into_iter().collect();
    names.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    out.push_str("\nMissing APIs, by the number of tests that stop there:\n");
    for (name, count) in names {
        let _ = writeln!(out, "{count:5} {name}");
    }
    if !only.is_empty() {
        let _ = writeln!(out, "\nOnly on the Rust DOM:\n{}", only.join("\n"));
    }
    (out, all)
}

#[test]
fn an_ignored_test_is_found_with_and_without_a_reason() {
    let log = "     Running tests/served.rs (target/b)\n\
        test one ... ignored\ntest two ... ignored, too slow\ntest three ... ok\n";
    let served = |name: &str| ("tests/served.rs".to_owned(), name.to_owned());
    assert_eq!(ignored(log), [served("one"), served("two")].into());
}

#[test]
fn a_test_that_should_panic_has_its_own_name() {
    let log = "     Running tests/served.rs (target/b)\n\
        test one - should panic ... ok\ntest two - should panic ... ignored\n";
    let served = |name: &str| ("tests/served.rs".to_owned(), name.to_owned());
    assert!(tests(log)[&served("one")].passed);
    assert_eq!(ignored(log), [served("two")].into());
}

#[test]
fn a_test_counts_when_it_starts_a_page_and_misses_no_api() {
    let jsdom = "     Running unittests src/lib.rs (target/a)\n\
        test one ... ok\ntest two ... ok\ntest three ... FAILED\ntest four ... ok\ntest six ... ok\n";
    let rust = "     Running unittests src/lib.rs (target/b)\n\
        test one ... ok\ntest two ... ok\ntest three ... ok\ntest four ... ok\ntest five ... ok\ntest six ... FAILED\n\n\
        successes:\n\n\
        ---- one stdout ----\na page runs on the Rust DOM\n\n\
        ---- two stdout ----\na page runs on the Rust DOM\n\
        TypeError: the Rust DOM has no Element.animate\n    at a.js\n\n\
        ---- three stdout ----\na page runs on the Rust DOM\n\n\
        successes:\n    one\n";
    let (table, pages) = table(jsdom, rust);
    assert_eq!(pages, 4);
    assert!(
        table.starts_with(
            "4 tests start a page. 1 start none and are not counted.\n\
             jsdom: 3 passed, 1 failed\n\
             Rust DOM: 2 passed, 2 failed. 1 of them pass on both.\n"
        ),
        "{table}"
    );
    assert!(table.contains("    1 Element.animate\n"), "{table}");
    assert!(
        table.ends_with("Only on the Rust DOM:\nsrc/lib.rs: three\n"),
        "{table}"
    );
}
