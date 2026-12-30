//! What becomes of a save while the pictures of a running server are made.

use super::{ArchivedMap, HotSession, ScreenMap, ServedPictures, test_support::model};
use dui_core::source_model::SourceModel;
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

const LIMIT: Duration = Duration::from_secs(10);

/// Pictures that are made all the time, until they rest.
#[derive(Default)]
struct Pictures {
    rest: AtomicBool,
    checking: Mutex<Vec<bool>>,
    /// Each word that they were told: the saved files, or where the page is by now.
    told: Mutex<Vec<String>>,
}

impl ServedPictures for Pictures {
    fn are_at_work(&self) -> bool {
        !self.rest.load(Ordering::SeqCst)
    }

    fn hear_of_saves(&self, files: &BTreeSet<String>) {
        let files: Vec<&str> = files.iter().map(String::as_str).collect();
        let mut told = self.told.lock().expect("told");
        told.push(files.join(","));
    }

    fn take_routes_note(&self, _: Option<&Value>) {}

    fn checking_routes(&self, checking: bool) {
        self.checking.lock().expect("checks").push(checking);
    }

    fn take_sources(&self, model: &SourceModel, _: Option<&ScreenMap>) {
        let line = model.components.first().map(|page| page.location.line);
        let mut told = self.told.lock().expect("told");
        told.push(format!("line {}", line.unwrap_or_default()));
    }
}

struct Project {
    folder: tempfile::TempDir,
    session: HotSession,
    pictures: Arc<Pictures>,
}

fn page(text: &str) -> String {
    format!("export default function Page() {{ return <p>{text}</p>; }}")
}

fn save(project: &Path, text: &str) {
    fs::write(project.join("Page.tsx"), text).expect("source");
}

impl Project {
    /// Beside pictures that are made already, with the sources read once.
    fn open() -> Self {
        let folder = tempfile::tempdir().expect("project");
        save(folder.path(), &page("one"));
        let session = HotSession::start(
            folder.path().to_owned(),
            vec![PathBuf::from("Page.tsx")],
            model(vec![], vec![]),
            ArchivedMap {
                nodes: Vec::new(),
                edges: Vec::new(),
                discovery: Value::Null,
            },
            None,
            false,
        );
        let pictures = Arc::new(Pictures::default());
        let project = Self {
            folder,
            session,
            pictures,
        };
        let pictures: Weak<dyn ServedPictures> = Arc::downgrade(&project.pictures) as _;
        project.session.stand_back_for(pictures);
        project.until(">one<", LIMIT);
        project
    }

    fn save(&self, text: &str) {
        save(self.folder.path(), text);
    }

    fn state(&self) -> Value {
        serde_json::to_value(self.session.response(None, None, false)).expect("state")
    }

    /// Whether the model has the text `text` between `>` and `<`.
    fn has(&self, text: &str) -> bool {
        let text = json!(text.trim_matches(['<', '>'])).to_string();
        self.state()["model"].to_string().contains(&text)
    }

    /// Waits until the model has `text`; how long that took.
    fn until(&self, text: &str, limit: Duration) -> Duration {
        let started = Instant::now();
        while !self.has(text) {
            assert!(started.elapsed() < limit, "{text}: {}", self.state());
            thread::sleep(Duration::from_millis(20));
        }
        started.elapsed()
    }

    fn told(&self) -> Vec<String> {
        self.pictures.told.lock().expect("told").clone()
    }
}

#[test]
fn a_route_check_releases_the_slot_even_if_the_entry_disappears() {
    let project = Project::open();
    let checks = || project.pictures.checking.lock().expect("checks").clone();
    let until = |count| {
        let start = Instant::now();
        while checks().len() < count {
            assert!(start.elapsed() < LIMIT, "checks: {:?}", checks());
            thread::sleep(Duration::from_millis(20));
        }
    };
    fs::remove_file(project.folder.path().join("Page.tsx")).expect("remove entry");
    until(2);
    assert_eq!(checks(), [true, false]);
    assert!(project.has(">one<"));
    project.save(&page("two"));
    until(4);
    project.until(">two<", LIMIT);
    assert_eq!(checks(), [true, false, true, false]);
}

#[test]
fn the_first_analysis_waits_for_nobody() {
    let started = Instant::now();
    Project::open();
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_save_is_analysed_as_soon_as_the_pictures_rest_and_is_called_old_until_then() {
    let project = Project::open();
    project.save(&page("two"));
    let old = json!({"status": "stale", "reason": "saved-sources-not-analysed-yet"});
    let started = Instant::now();
    while project.state()["watch"] != old {
        assert!(started.elapsed() < LIMIT, "{}", project.state());
        thread::sleep(Duration::from_millis(20));
    }
    assert!(!project.has(">two<"), "the pictures are at work");
    assert_eq!(project.told().last().map(String::as_str), Some("Page.tsx"));

    project.pictures.rest.store(true, Ordering::SeqCst);
    project.until(">two<", LIMIT);
    let started = Instant::now();
    while project.told().last().map(String::as_str) != Some("line 1") {
        assert!(started.elapsed() < LIMIT, "{:?}", project.told());
        thread::sleep(Duration::from_millis(20));
    }
    let new = json!({"status": "ready", "reason": null});
    assert_eq!(project.state()["watch"], new);
}

#[test]
fn a_save_is_analysed_within_ten_seconds_while_saves_and_pictures_never_stop() {
    let project = Project::open();
    let ended = AtomicBool::new(false);
    thread::scope(|scope| {
        scope.spawn(|| {
            for number in 0.. {
                if ended.load(Ordering::SeqCst) {
                    return;
                }
                let other = format!("export const number = {number};");
                fs::write(project.folder.path().join("other.ts"), other).expect("source");
                thread::sleep(Duration::from_millis(300));
            }
        });
        thread::sleep(Duration::from_secs(1));
        project.save(&page("two"));
        let started = Instant::now();
        while !project.has(">two<") && started.elapsed() < LIMIT * 3 {
            thread::sleep(Duration::from_millis(20));
        }
        let took = started.elapsed();
        ended.store(true, Ordering::SeqCst);
        assert!(took < LIMIT, "{took:?}");
    });
}

#[test]
fn a_screen_without_a_picture_gets_what_was_saved_last_at_once() {
    let project = Project::open();
    project.save(&page("two"));
    // The server went away in the same moment.
    project.session.need_sources();
    let took = project.until(">two<", LIMIT);
    assert!(took < Duration::from_secs(4), "{took:?}");
}

#[test]
fn a_save_that_is_taken_back_leaves_nothing_old() {
    let project = Project::open();
    let file = project.folder.path().join("Page.tsx");
    let before = fs::metadata(&file).and_then(|file| file.modified());
    project.save(&page("two"));
    let started = Instant::now();
    while project.told().last().map(String::as_str) != Some("Page.tsx") {
        assert!(started.elapsed() < LIMIT, "{:?}", project.told());
        thread::sleep(Duration::from_millis(20));
    }
    project.save(&page("one"));
    let opened = fs::File::options().write(true).open(&file).expect("file");
    opened.set_modified(before.expect("time")).expect("time");
    while project.state()["watch"]["status"] != "ready" {
        assert!(started.elapsed() < LIMIT, "{}", project.state());
        thread::sleep(Duration::from_millis(20));
    }
    assert!(project.has(">one<"));
}
