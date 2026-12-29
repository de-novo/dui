//! Fails when a test of the document worker is lost on the DOM in Rust, or gained and not recorded.
use crate::{
    Result,
    suites::{self, Test},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    fs,
    path::Path,
};

/// The tests that still fail on the DOM in Rust, by suite and name. All others must pass. Those
/// after the line [`REFUSES`] pass although an API was missing, because they ask for that.
pub const FILE: &str = "crates/dui-render-browserless/tests/rust-dom-failing.txt";
const LEAST: &str = "# Tests that start a page, at least: ";

const REFUSES: &str = "# These pass, and ask on purpose for something that is refused:";

type Key = (String, String);

/// Runs the tests on the DOM in Rust and compares them with the list. `write` takes the lines out
/// of the list that no longer belong there. It never adds one.
pub fn run(folder: &Path, write: bool) -> Result {
    fs::create_dir_all(folder)?;
    let (names, listed) = suites::log(folder, "names.log", "1", &["--list", "--format", "terse"])?;
    if !listed {
        return Err(format!("the tests did not build:\n{names}").into());
    }
    let (log, _) = suites::log(folder, "rust.log", "1", &["--show-output"])?;
    let mut results = suites::tests(&log);
    // An ignored test guards nothing, so it needs a line like one that fails.
    for key in suites::ignored(&log) {
        results.entry(key).or_default();
    }
    let list = fs::read_to_string(FILE)?;
    let report = compare(&suites::names(&names), &results, &list)?;
    print!("{}", report.text());
    for key in report.lost.keys() {
        if let Some(test) = results.get(key) {
            eprintln!("\n---- {}\n{}", line(key), test.output);
        }
    }
    if write && report.complete() {
        fs::write(FILE, report.list(&list))?;
        eprintln!("wrote {FILE}");
    }
    if report.passed() || write && report.complete() && report.lost.is_empty() {
        return Ok(());
    }
    Err(format!("the tests on the Rust DOM do not match {FILE}").into())
}

#[derive(Debug, Default)]
struct Report {
    /// Tests that fail and are not listed, with the APIs that they missed.
    lost: BTreeMap<Key, String>,
    /// Listed tests that pass, and those that no longer ask for something that is refused.
    gained: BTreeSet<Key>,
    /// Listed tests that no program has.
    gone: BTreeSet<Key>,
    /// Tests of a program without a result: the run was cut off.
    unanswered: BTreeSet<Key>,
    tests: usize,
    passed: usize,
    pages: usize,
    passed_pages: usize,
    least: usize,
}

fn line((suite, name): &Key) -> String {
    format!("{suite}: {name}")
}

fn compare(names: &BTreeSet<Key>, results: &BTreeMap<Key, Test>, list: &str) -> Result<Report> {
    let mut report = Report {
        tests: names.len(),
        least: list
            .lines()
            .find_map(|line| line.strip_prefix(LEAST))
            .ok_or_else(|| format!("{FILE} has no line \"{LEAST}\""))?
            .trim()
            .parse()?,
        ..Report::default()
    };
    let (mut listed, mut refuses) = (BTreeSet::new(), BTreeSet::new());
    let mut on_purpose = false;
    for text in list.lines() {
        on_purpose |= text == REFUSES;
        if text.starts_with('#') {
            continue;
        }
        let (suite, name) = text
            .split_once(": ")
            .ok_or_else(|| format!("{FILE}: \"{text}\" is not `suite: test`"))?;
        let key = (suite.to_owned(), name.to_owned());
        if on_purpose {
            refuses.insert(key);
        } else {
            listed.insert(key);
        }
    }
    let both: Vec<_> = listed.intersection(&refuses).map(line).collect();
    if !both.is_empty() {
        return Err(format!("{FILE} has two lines for {}", both.join(", ")).into());
    }
    let gone = listed.union(&refuses).filter(|key| !names.contains(*key));
    report.gone = gone.cloned().collect();
    for key in names {
        let Some(test) = results.get(key) else {
            report.unanswered.insert(key.clone());
            continue;
        };
        let missing = suites::missing(&test.output);
        // Some tests expect an error. A missing API is not the one that they mean, unless the list
        // says so.
        let refused = refuses.contains(key);
        let passed = test.passed && (missing.is_empty() || refused);
        let page = test.output.contains(suites::RUNS);
        report.passed += usize::from(passed);
        report.pages += usize::from(page);
        report.passed_pages += usize::from(page && passed);
        if passed && (listed.contains(key) || refused && missing.is_empty()) {
            report.gained.insert(key.clone());
        } else if !passed && !listed.contains(key) {
            let missing: Vec<_> = missing.into_iter().collect();
            report.lost.insert(key.clone(), missing.join(", "));
        }
    }
    Ok(report)
}

impl Report {
    /// Every test has a result, and no fewer than before start a page.
    fn complete(&self) -> bool {
        self.unanswered.is_empty() && self.pages >= self.least
    }

    fn passed(&self) -> bool {
        self.complete() && self.lost.is_empty() && self.gained.is_empty() && self.gone.is_empty()
    }

    /// The result in Markdown, for the summary of the job.
    fn text(&self) -> String {
        let mut out = format!(
            "**Rust DOM: {} of {} page tests pass.** With those that start no page, {} of {} pass.\n",
            self.passed_pages, self.pages, self.passed, self.tests
        );
        if self.pages < self.least {
            let _ = writeln!(
                out,
                "\nOnly {} tests start a page, and there were at least {}.",
                self.pages, self.least
            );
        }
        let lost = self
            .lost
            .iter()
            .map(|(key, missing)| match missing.as_str() {
                "" => format!("`{}`", line(key)),
                missing => format!("`{}`: no {missing}", line(key)),
            });
        let plain =
            |keys: &BTreeSet<Key>| keys.iter().map(|key| format!("`{}`", line(key))).collect();
        for (title, tests) in [
            (
                "Lost: fails or is ignored, and is not in the list",
                lost.collect(),
            ),
            (
                "Gained: passes without a missing API, take it out of the list",
                plain(&self.gained),
            ),
            ("Gone: in the list, but no such test", plain(&self.gone)),
            ("No result: the run was cut off", plain(&self.unanswered)),
        ] {
            let tests: Vec<String> = tests;
            if !tests.is_empty() {
                let _ = writeln!(out, "\n{title} ({})\n", tests.len());
                for test in tests {
                    let _ = writeln!(out, "- {test}");
                }
            }
        }
        out
    }

    /// The list without the gained and the gone tests, and with the present number of pages.
    fn list(&self, list: &str) -> String {
        let drop: BTreeSet<_> = self.gained.iter().chain(&self.gone).map(line).collect();
        let mut out = String::new();
        for text in list.lines().filter(|text| !drop.contains(*text)) {
            if text.starts_with(LEAST) {
                let _ = writeln!(out, "{LEAST}{}", self.pages);
            } else {
                let _ = writeln!(out, "{text}");
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: &str = "     Running unittests src/lib.rs (target/a)\n\
        steady: test\nold: test\n     Running tests/served.rs (target/b)\nsteady: test\n";
    const LIST: &str = "# A comment.\n# Tests that start a page, at least: 2\nsrc/lib.rs: old\n";

    fn log(steady: &str, old: &str, served: &str) -> String {
        format!(
            "     Running unittests src/lib.rs (target/a)\ntest steady ... {steady}\ntest old ... {old}\n\n\
             ---- steady stdout ----\na page runs on the Rust DOM\n\n\
             ---- old stdout ----\na page runs on the Rust DOM\n\
             TypeError: the Rust DOM has no Element.animate\n    at a.js\n\n\
             \x20    Running tests/served.rs (target/b)\n{served}"
        )
    }

    fn report(log: &str, list: &str) -> Report {
        compare(&suites::names(NAMES), &suites::tests(log), list).expect("a list")
    }

    const SERVED: &str = "test steady ... ok\n";

    #[test]
    fn a_run_that_matches_the_list_passes() {
        let report = report(&log("ok", "FAILED", SERVED), LIST);
        assert!(report.passed(), "{report:?}");
        assert_eq!(
            report.text(),
            "**Rust DOM: 1 of 2 page tests pass.** With those that start no page, 2 of 3 pass.\n"
        );
        assert_eq!(report.list(LIST), LIST);
    }

    #[test]
    fn a_lost_test_fails_and_is_never_written_to_the_list() {
        let report = report(&log("FAILED", "FAILED", SERVED), LIST);
        assert!(!report.passed() && report.complete());
        assert!(
            report.text().contains("- `src/lib.rs: steady`\n"),
            "{}",
            report.text()
        );
        assert_eq!(report.list(LIST), LIST);
    }

    #[test]
    fn a_test_that_passes_without_an_api_is_lost() {
        let list = LIST.replace("src/lib.rs: old\n", "");
        let report = report(&log("ok", "ok", SERVED), &list);
        assert!(!report.passed());
        let text = report.text();
        assert!(
            text.contains("- `src/lib.rs: old`: no Element.animate\n"),
            "{text}"
        );
    }

    #[test]
    fn a_test_may_ask_for_a_refusal_when_the_list_says_so() {
        let failing = LIST.replace("src/lib.rs: old\n", "");
        let list = format!("{failing}{REFUSES}\nsrc/lib.rs: old\n");
        let good = report(&log("ok", "ok", SERVED), &list);
        assert!(good.passed(), "{good:?}");
        assert_eq!((good.passed_pages, good.pages), (2, 2));
        // It still has to pass.
        let lost = report(&log("ok", "FAILED", SERVED), &list);
        assert_eq!(lost.lost.len(), 1);
    }

    #[test]
    fn a_test_that_no_longer_asks_for_a_refusal_loses_its_line() {
        let list = format!("{LIST}{REFUSES}\n");
        let more = format!("{list}src/lib.rs: steady\n");
        let report = report(&log("ok", "FAILED", SERVED), &more);
        assert!(!report.passed());
        assert_eq!(report.gained.len(), 1);
        assert_eq!(report.list(&more), list);
    }

    #[test]
    fn a_test_has_one_line() {
        let twice = format!("{LIST}{REFUSES}\nsrc/lib.rs: old\n");
        assert!(compare(&BTreeSet::new(), &BTreeMap::new(), &twice).is_err());
    }

    #[test]
    fn a_gained_test_fails_until_its_line_is_gone() {
        let list = format!("{LIST}tests/served.rs: steady\n");
        let report = report(&log("ok", "FAILED", SERVED), &list);
        assert!(!report.passed());
        assert!(report.text().contains("Gained"), "{}", report.text());
        assert_eq!(report.list(&list), LIST);
    }

    #[test]
    fn a_listed_test_that_no_longer_exists_fails() {
        let list = format!("{LIST}tests/served.rs: renamed\n");
        let report = report(&log("ok", "FAILED", SERVED), &list);
        assert!(!report.passed());
        assert!(
            report.text().contains("- `tests/served.rs: renamed`\n"),
            "{}",
            report.text()
        );
        assert_eq!(report.list(&list), LIST);
    }

    #[test]
    fn a_run_that_is_cut_off_fails() {
        let report = report(&log("ok", "FAILED", ""), LIST);
        assert!(!report.passed() && !report.complete());
        assert!(
            report.text().contains("- `tests/served.rs: steady`\n"),
            "{}",
            report.text()
        );
    }

    #[test]
    fn fewer_pages_than_before_fail() {
        let more = LIST.replace("least: 2", "least: 3");
        let report = report(&log("ok", "FAILED", SERVED), &more);
        assert!(!report.passed() && !report.complete());
        assert!(
            report.text().contains("Only 2 tests start a page"),
            "{}",
            report.text()
        );
    }

    #[test]
    fn no_tests_at_all_fail() {
        let report = compare(&BTreeSet::new(), &BTreeMap::new(), LIST).expect("a list");
        assert!(!report.passed() && !report.complete());
    }

    #[test]
    fn a_line_without_a_suite_is_an_error() {
        assert!(compare(&BTreeSet::new(), &BTreeMap::new(), "old\n").is_err());
        assert!(compare(&BTreeSet::new(), &BTreeMap::new(), &format!("{LIST}old\n")).is_err());
    }
}
