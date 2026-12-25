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
    named.map(|line| line.chars().take(200).collect()).collect()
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
    let started = Instant::now();
    while !server.asked.lock().expect("asked").contains_key("/part.js") {
        assert!(started.elapsed() < PATIENCE, "the page is not told");
        thread::sleep(Duration::from_millis(20));
    }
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
