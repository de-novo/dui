use super::*;
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
};
struct Fake {
    dir: tempfile::TempDir,
    launches: RefCell<Vec<String>>,
    frames: RefCell<VecDeque<u8>>,
    ready: Cell<bool>,
    waits: Cell<usize>,
}
impl Device for Fake {
    fn wait(&self, _: u64) {
        self.waits.set(self.waits.get() + 1);
    }
    fn launch(&self, panel: &str) -> Result {
        self.launches.borrow_mut().push(panel.to_owned());
        if self.ready.get() {
            let name = if panel.is_empty() { "page" } else { panel };
            fs::write(self.dir.path().join(format!("{name}.json")), "{}")?;
        }
        Ok(())
    }
    fn screenshot(&self) -> Result<Vec<u8>> {
        let dir = self.dir.path();
        if let Ok(ask) = fs::read_to_string(dir.join("ask.txt")) {
            let (_, name) = ask.split_once(' ').ok_or("missing question number")?;
            if name == "broken" {
                fs::write(dir.join("broken.txt"), "bad panel")?;
            } else if name != "absent" {
                fs::write(dir.join(format!("{name}.json")), "{}")?;
            }
        }
        Ok(vec![
            self.frames.borrow_mut().pop_front().unwrap_or_default(),
        ])
    }
}
fn host() -> Result<Host<Fake>> {
    let dir = tempfile::tempdir()?;
    let docs = dir.path().to_owned();
    let device = Fake {
        dir,
        launches: RefCell::default(),
        frames: RefCell::default(),
        ready: Cell::new(true),
        waits: Cell::new(0),
    };
    Ok(Host {
        device,
        documents: docs,
        questions: 0,
        open: false,
    })
}
#[test]
fn waits_for_two_identical_nonempty_frames_and_reopens_after_a_scene() -> Result {
    let mut h = host()?;
    h.device.frames.borrow_mut().extend([0, 0, 1, 2, 2]);
    assert_eq!(h.show("panel", false, Some(&[0]))?, (vec![2], 5));
    assert_eq!(fs::read_to_string(h.documents.join("ask.txt"))?, "1 panel");
    h.show("next", false, None)?;
    assert_eq!(h.device.launches.borrow().len(), 1);
    h.show("launch", true, None)?;
    assert!(!h.open);
    h.show("last", false, None)?;
    assert_eq!(*h.device.launches.borrow(), ["", "launch", ""]);
    assert_eq!(h.questions, 3);
    Ok(())
}
#[test]
fn failed_launch_exhausts_three_attempts_before_a_question() -> Result {
    let mut h = host()?;
    h.device.ready.set(false);
    assert_eq!(
        h.show("page", false, None)
            .expect_err("no page")
            .to_string(),
        "the application did not open"
    );
    assert_eq!(h.device.launches.borrow().len(), 3);
    assert_eq!(h.device.waits.get(), 60);
    assert_eq!(h.questions, 0);
    Ok(())
}
#[test]
fn distinguish_empty_unstable_missing_and_rejected_panels() -> Result {
    let mut h = host()?;
    for (name, reason) in [
        ("empty", "it opened and drew nothing"),
        ("absent", "it did not open"),
        ("broken", "UIKit threw: bad panel"),
        ("changing", "its picture never stood still"),
    ] {
        if name == "changing" {
            h.device.frames.borrow_mut().extend(1..=20);
        }
        assert_eq!(
            h.show(name, false, Some(&[0]))
                .expect_err("capture failure")
                .to_string(),
            reason
        );
        assert!(!h.open);
    }
    Ok(())
}
#[test]
fn reads_first_language_and_keeps_the_source_order() -> Result {
    check_language("(\n   \"en-US\",\n   fr\n)")?;
    assert!(check_language("(ko, en)").is_err());
    let cases = cases(&root().join("scripts/platforms/ios-panels-host"))?;
    let split = cases.partition_point(|(_, scene)| !*scene);
    assert!(split > 0 && split < cases.len());
    assert!(cases[split..].iter().all(|(_, scene)| *scene));
    Ok(())
}

#[test]
fn installed_host_orders_edge_panels_before_files_and_scenes() -> Result {
    let ids = cases(&root().join("scripts/platforms/ios-panels-host"))?;
    let (panels, scenes) = ids.split_at(186);
    assert!(panels.iter().all(|(_, scene)| !scene));
    assert_eq!(scenes.len(), 8);
    assert!(scenes.iter().all(|(_, scene)| *scene));
    let start = panels
        .iter()
        .position(|(name, _)| name == "refresh-tinted")
        .expect("last interaction");
    let slice = panels[start + 1..start + 7]
        .iter()
        .map(|(name, _)| name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        slice,
        [
            "status-bar",
            "status-bar-dark-content",
            "status-bar-light-content",
            "status-bar-hidden",
            "home-indicator-hidden",
            "file-menu"
        ]
    );
    Ok(())
}
