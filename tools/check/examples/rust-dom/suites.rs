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

/// Only an unfiltered, completed libtest run can repair a split row.
fn complete_summary(summary: &str, passed: usize, failed: usize, ignored: usize) -> bool {
    let outcome = if failed == 0 { "ok" } else { "FAILED" };
    let counts = format!(
        "{outcome}. {passed} passed; {failed} failed; {ignored} ignored; 0 measured; 0 filtered out; finished in "
    );
    let Some((seconds, fraction)) = summary
        .strip_prefix(&counts)
        .and_then(|time| time.strip_suffix('s'))
        .and_then(|time| time.split_once('.'))
    else {
        return false;
    };
    [seconds, fraction]
        .iter()
        .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
}

/// Cargo and the worker share a log. Diagnostics can split a result before its
/// status. Use only the named lists of a completed --show-output suite, and
/// only when they agree with the other result lines and the harness counts.
/// Key by line number so repeated names cannot cross suite boundaries.
fn statuses(log: &str) -> BTreeMap<usize, bool> {
    let mut answers = BTreeMap::new();
    let mut seen = BTreeMap::new();
    let mut current = String::new();
    let mut running = None;
    let mut rows = BTreeMap::new();
    let mut listed = BTreeMap::new();
    let mut ignored = 0;
    let mut section = None;
    let mut valid = false;
    for (index, line) in log.lines().enumerate() {
        if let Some(name) = suite(line) {
            current = name;
            running = None;
            ignored = 0;
            rows.clear();
            listed.clear();
            section = None;
            valid = true;
        } else if let Some(count) = line.strip_prefix("running ") {
            if running.is_some() || !rows.is_empty() || ignored != 0 {
                valid = false;
            }
            running = count
                .strip_suffix(" tests")
                .or_else(|| count.strip_suffix(" test"))
                .and_then(|n| n.parse::<usize>().ok());
        } else if let Some(summary) = line.strip_prefix("test result: ") {
            let passed = listed.values().filter(|&&ok| ok).count();
            let failed = listed.len() - passed;
            if valid
                && running == Some(listed.len() + ignored)
                && complete_summary(summary, passed, failed, ignored)
                && rows.len() == listed.len()
                && rows.iter().all(|(name, (_, status))| {
                    listed.get(name).is_some_and(|&ok| match *status {
                        "ok" => ok,
                        "FAILED" => !ok,
                        _ => true,
                    })
                })
            {
                for (name, (row, status)) in &rows {
                    if !matches!(*status, "ok" | "FAILED") {
                        answers.insert(*row, listed[name]);
                    }
                }
            }
            valid = false;
        } else if let Some((name, status)) = result(line) {
            // A second run of the same test makes the result ambiguous in
            // either order. Keep explicit failures, never a duplicate pass.
            if let Some((previous, old)) = seen.insert((current.clone(), name), (index, status)) {
                if old != "FAILED" {
                    answers.remove(&previous);
                }
                valid = false;
            } else if status == "ok" {
                answers.insert(index, true);
            }
            if status == "FAILED" {
                answers.insert(index, false);
            }
            if status == "ignored" || status.starts_with("ignored,") {
                ignored += 1;
            } else {
                rows.insert(name, (index, status));
            }
        } else if matches!(line, "successes:" | "failures:") {
            section = Some(line == "successes:");
        } else if let (Some(ok), Some(name)) = (section, line.strip_prefix("    ")) {
            if listed.insert(name, ok).is_some() {
                valid = false;
            }
        } else {
            section = None;
        }
    }
    answers
}

/// The tests of a log by suite and name. An ignored test is not among them.
pub fn tests(log: &str) -> BTreeMap<(String, String), Test> {
    let mut all: BTreeMap<_, Test> = BTreeMap::new();
    let answers = statuses(log);
    let (mut suite, mut open) = (String::new(), None);
    for (index, line) in log.lines().enumerate() {
        if let Some(name) = self::suite(line) {
            suite = name;
            open = None;
        } else if let Some((name, _)) = result(line) {
            if let Some(&passed) = answers.get(&index) {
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

#[test]
fn warnings_can_split_a_status_but_cannot_supply_one() {
    let rows = "     Running tests/served.rs (target/b)\nrunning 3 tests\n\
        test one ... (node:1) ExperimentalWarning: VM Modules\n\
        (node:2) ExperimentalWarning: VM Modules\nok\n\
        test two ... TypeError: interrupted\n    at worker\nFAILED\ntest three ... ok\n\
        successes:\n\n---- one stdout ----\na page runs on the Rust DOM\n\n\
        successes:\n    one\n    three\n\n\
        failures:\n\n---- two stdout ----\nTypeError: the Rust DOM has no Window.foo\n\n\
        failures:\n    two\n\n";
    let totals = "test result: FAILED. 2 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s\n";
    let key = |name: &str| ("tests/served.rs".to_owned(), name.to_owned());
    let complete = format!("{rows}{totals}");
    let found = tests(&complete);
    assert_eq!(found.len(), 3);
    assert!(found[&key("one")].passed && found[&key("one")].output.contains(RUNS));
    assert!(!found[&key("two")].passed);
    assert!(missing(&found[&key("two")].output).contains("Window.foo"));
    for incomplete in [
        rows.to_owned(),
        complete.replace("running 3 tests", "running 4 tests"),
        complete.replace("running 3 tests\n", ""),
        complete
            .split_once(" 0 measured")
            .expect("summary")
            .0
            .to_owned(),
        complete.replace("0.01s", "0.01"),
        format!("{rows}     Running tests/other.rs (target/c)\nok\n{totals}"),
        complete.replace("2 passed", "3 passed"),
        complete.replace("0 ignored", "1 ignored"),
        complete.replace("    two\n", "    one\n"),
        complete.replace("three ... ok", "three ... FAILED"),
        "     Running tests/served.rs (target/b)\ntest one ... warning\nok\n".to_owned(),
    ] {
        assert!(
            !tests(&incomplete).contains_key(&key("one")),
            "{incomplete}"
        );
    }
}

#[test]
fn a_split_status_cannot_replace_a_failure_or_an_ignored_test() {
    let header = "     Running tests/a.rs (target/a)\nrunning 1 test\n";
    let split = "test x ... warning\nok\nsuccesses:\n    x\n\n\
        test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s\n";
    let failed = "test x ... FAILED\nfailures:\n    x\n\n\
        test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s\n";
    let key = ("tests/a.rs".to_owned(), "x".to_owned());
    let ok = split.replace("warning\nok", "ok");
    let broken = failed.replace(" ... FAILED", " ... warning\nFAILED");
    for log in [
        format!("{header}{ok}{header}{broken}"),
        format!("{header}{broken}{header}{ok}"),
        format!("{header}{ok}{header}{split}"),
        format!("{header}{split}{header}{ok}"),
    ] {
        assert!(!tests(&log).contains_key(&key), "{log}");
    }
    for log in [
        format!("{header}{failed}{header}{split}"),
        format!("{header}{split}{header}{failed}"),
        format!("{header}{failed}{header}test x ... ok\n"),
    ] {
        assert!(!tests(&log)[&key].passed);
    }
    let ignored = format!("{header}test x ... ignored\n{split}")
        .replace("running 1 test", "running 2 tests")
        .replace("0 ignored", "1 ignored");
    assert!(!tests(&ignored).contains_key(&key));
    let other = header.replace("tests/a.rs", "tests/b.rs");
    let distinct = tests(&format!("{header}{split}{other}{failed}"));
    assert!(distinct[&key].passed);
    assert!(!distinct[&("tests/b.rs".to_owned(), "x".to_owned())].passed);
}
