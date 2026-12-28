//! What is left of the viewer once it was interrupted.

use super::developer_server::{PATIENCE, Server, Viewer, is_current};
use std::{
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};

/// The processes whose command names something in `folder`.
pub fn processes_in(folder: &Path) -> Vec<String> {
    // The rest of the path has more than one spelling.
    let end = folder.components().rev().take(2).collect::<Vec<_>>();
    let end: PathBuf = end.into_iter().rev().collect();
    let end = end.to_str().expect("name");
    let table = Command::new("ps")
        .args(["-axww", "-o", "pid=,command="])
        .output();
    let table = table.expect("ps").stdout;
    let table = String::from_utf8_lossy(&table);
    let named = table.lines().filter(|line| line.contains(end));
    named.map(str::to_owned).collect()
}

fn files_in(folder: &Path) -> Vec<PathBuf> {
    let files = folder.read_dir().expect("folder").flatten();
    files.map(|file| file.path()).collect()
}

#[test]
fn an_interrupted_viewer_leaves_no_folder_and_no_process() {
    let server = Server::default();
    let script = "new EventSource('/events').onmessage = ({ data }) => import(data);
document.querySelector('main').textContent = 'Here'";
    let mut viewer = Viewer::open(&server, script);
    viewer.until("the page opens", is_current);
    server.wait_for_the_open_page();
    // The page never comes to rest again, so that its process works while dui ends.
    server.update("/part.js", "for (;;);");
    let temporary = viewer.temporary();
    assert!(!processes_in(&temporary).is_empty());
    assert!(!files_in(&temporary).is_empty());

    let status = viewer.interrupt();
    let files = files_in(&temporary);
    // The table can still have a process that was just killed.
    thread::sleep(Duration::from_millis(500));
    let processes = processes_in(&temporary);
    for process in &processes {
        // Its page would go on for ever.
        let number = process.split_whitespace().next().expect("number");
        let ended = Command::new("kill").args(["-KILL", number]).status();
        assert!(ended.is_ok());
    }
    assert_eq!((files, processes), (Vec::new(), Vec::new()));
    assert_eq!(status.code(), Some(128 + 15));
}

#[test]
fn a_killed_viewer_is_cleaned_up_after_by_the_next_dui_and_a_living_one_is_not() {
    let script = "document.querySelector('main').textContent = 'Here'";
    let server = Server::default();
    let mut viewer = Viewer::open(&server, script);
    viewer.until("the page opens", is_current);
    let temporary = viewer.temporary();
    let living = files_in(&temporary);
    assert_eq!(living.len(), 1);
    viewer.run_another();
    thread::sleep(Duration::from_millis(500));
    assert_eq!(files_in(&temporary), living);
    viewer.card();

    viewer.kill();
    assert_eq!(files_in(&temporary), living, "nobody could remove it");
    let started = Instant::now();
    while !files_in(&temporary).is_empty() {
        assert!(started.elapsed() < PATIENCE, "it stays");
        viewer.run_another();
    }
}

/// How long the pages of a dui that is gone may take to end.
const END: Duration = Duration::from_secs(2);

/// Fails when a process of `folder` is there for longer than a page may take to end, and ends it.
fn assert_all_end(folder: &Path, what: &str) {
    let started = Instant::now();
    let mut left = processes_in(folder);
    while !left.is_empty() && started.elapsed() < END {
        thread::sleep(Duration::from_millis(50));
        left = processes_in(folder);
    }
    for process in &left {
        let number = process.split_whitespace().next().expect("number");
        let ended = Command::new("kill").args(["-KILL", number]).status();
        assert!(ended.is_ok());
    }
    assert!(left.is_empty(), "{what}: {left:?}");
}

#[test]
fn a_killed_viewer_leaves_no_page_that_waits_and_none_that_computes() {
    let server = Server::default();
    let script = "new EventSource('/events').onmessage = ({ data }) => import(data);
document.querySelector('main').textContent = 'Here'";
    for part in [None, Some("for (;;);")] {
        let mut viewer = Viewer::open(&server, script);
        viewer.until("the page opens", is_current);
        server.wait_for_the_open_page();
        if let Some(part) = part {
            server.update("/part.js", part);
        }
        let temporary = viewer.temporary();
        assert!(!processes_in(&temporary).is_empty());
        viewer.kill();
        assert_all_end(&temporary, part.unwrap_or("it waits"));
    }
}

#[test]
fn a_viewer_that_is_dropped_with_its_folder_while_a_page_starts_leaves_none() {
    // A page starts in a tenth of a second. It must not matter how far it is.
    thread::scope(|scope| {
        for delay in [0, 30, 60, 90, 120, 200] {
            scope.spawn(move || {
                let server = Server::default();
                let script = "document.querySelector('main').textContent = 'Here'";
                let viewer = Viewer::open(&server, script);
                viewer.cards();
                let temporary = viewer.temporary();
                let started = Instant::now();
                while processes_in(&temporary).is_empty() {
                    assert!(started.elapsed() < PATIENCE, "no page starts");
                }
                thread::sleep(Duration::from_millis(delay));
                drop(viewer);
                assert_all_end(&temporary, &format!("after {delay} ms"));
            });
        }
    });
}

#[test]
fn server_and_viewer_end_together_as_the_follow_worker_starts() {
    for delay in [0, 100, 250] {
        let server = Server::default();
        let mut viewer = Viewer::open(
            &server,
            "new EventSource('/events'); document.querySelector('main').textContent = 'Here';",
        );
        viewer.cards();
        let temporary = viewer.temporary();
        let started = Instant::now();
        while !processes_in(&temporary)
            .iter()
            .any(|line| line.contains("/worker.js") && line.contains(" --follow"))
        {
            assert!(started.elapsed() < PATIENCE, "no follow worker");
            thread::sleep(Duration::from_millis(10));
        }
        thread::sleep(Duration::from_millis(delay));
        server.stop();
        viewer.kill();
        assert_all_end(&temporary, &format!("server stopped at {delay} ms"));
    }
}

// Relinking the CLI must not prevent an already open viewer from starting its next worker.
#[cfg(target_os = "linux")]
#[test]
fn a_viewer_can_start_another_worker_after_its_executable_is_replaced() {
    let binary = Path::new(env!("CARGO_BIN_EXE_dui"));
    let dir = tempfile::tempdir_in(binary.parent().expect("build")).expect("private link");
    let link = dir.path().join("dui");
    std::fs::hard_link(binary, &link).expect("link");
    let server = Server::default();
    let viewer = Viewer::open_using(
        &server,
        "new EventSource('/events').onmessage = () => location.reload();
         document.querySelector('main').textContent = 'Here';",
        &link,
    );
    let first = viewer.until("the page opens", is_current);
    server.wait_for_the_open_page();
    std::fs::remove_file(link).expect("unlink the private executable");
    server.save(Some(
        "document.querySelector('main').textContent = 'Next';".to_owned(),
    ));
    let card = viewer.until("the next worker opens", |card| {
        (is_current(card) && card.picture != first.picture) || card.condition == "failed"
    });
    assert!(is_current(&card), "{card:?}");
    assert!(viewer.picture(&card).contains("Next"));
}
