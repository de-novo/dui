//! What is left of the viewer once it was interrupted.

use super::developer_server::{PATIENCE, Server, Viewer, is_current};
use std::{
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};

/// The processes whose command names something in `folder`.
fn processes_in(folder: &Path) -> Vec<String> {
    let folder = folder.canonicalize().expect("folder");
    let folder = folder.to_str().expect("name");
    let table = Command::new("ps")
        .args(["-axww", "-o", "pid=,command="])
        .output();
    let table = table.expect("ps").stdout;
    let table = String::from_utf8_lossy(&table);
    let named = table.lines().filter(|line| line.contains(folder));
    named.map(|line| line.chars().take(200).collect()).collect()
}

fn files_in(folder: &Path) -> Vec<PathBuf> {
    let files = folder.read_dir().expect("folder").flatten();
    files.map(|file| file.path()).collect()
}

#[test]
fn an_interrupted_viewer_leaves_no_folder_and_no_process() {
    let server = Server::default();
    let mut viewer = Viewer::open(
        &server,
        "document.querySelector('main').textContent = 'Here'",
    );
    viewer.until("the page opens", is_current);
    // The next page never comes to rest, so that its process works while dui ends.
    server.save(Some("for (;;);".to_owned()));
    viewer.until("the page opens again", |card| !is_current(card));
    let temporary = viewer.temporary();
    let started = Instant::now();
    while processes_in(&temporary).is_empty() {
        assert!(started.elapsed() < PATIENCE, "no worker runs");
        thread::sleep(Duration::from_millis(20));
    }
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
