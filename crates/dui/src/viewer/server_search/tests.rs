use super::{ServerSearch, Servers, candidates};
use crate::loopback::Listener;
use std::{
    fs,
    io::{Read as _, Write as _},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
};

struct Fixture {
    port: u16,
    questions: Arc<AtomicUsize>,
    done: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.done.store(true, Ordering::SeqCst);
        // Wake accept so the test never leaves a listener behind.
        let _ = TcpStream::connect((Ipv4Addr::LOCALHOST, self.port));
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// A server that answers `documents` with HTML, and all else with data. Counts the questions.
fn serve(documents: &'static [&'static str]) -> Fixture {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("bind");
    let port = listener.local_addr().expect("address").port();
    let questions = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&questions);
    let done = Arc::new(AtomicBool::new(false));
    let stop = Arc::clone(&done);
    let worker = thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            if stop.load(Ordering::SeqCst) {
                break;
            }
            count.fetch_add(1, Ordering::SeqCst);
            let mut request = [0; 2048];
            let length = stream.read(&mut request).unwrap_or(0);
            let request = String::from_utf8_lossy(&request[..length]).into_owned();
            let path = request.split(' ').nth(1).unwrap_or_default();
            let kind = if documents.contains(&path) {
                "text/html; charset=utf-8"
            } else {
                "application/json"
            };
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: 2\r\n\r\nok"
            );
        }
    });
    Fixture {
        port,
        questions,
        done,
        thread: Some(worker),
    }
}

fn listener(process: u32, folder: &Path, port: u16) -> Listener {
    Listener {
        process,
        parent: 1,
        program: "server".to_owned(),
        folder: folder.to_owned(),
        address: format!("127.0.0.1:{port}"),
    }
}

fn search(project: &Path) -> ServerSearch {
    let routes = ["/", "/users", "/tasks"].map(str::to_owned);
    ServerSearch::new(project, &routes, Servers::default())
}

/// The process that is found among `all`; it is known from then on.
fn find(search: &ServerSearch, all: &[Listener]) -> Option<u32> {
    let (listener, origin) = search.0.find(all)?;
    let live = search.0.servers.add(origin);
    search.0.known.lock().expect("known").server = Some((super::identity(&listener), live));
    Some(listener.process)
}

#[test]
fn the_server_that_answers_the_screens_with_documents_is_found() {
    let folder = tempfile::tempdir().expect("folder");
    let project = folder.path().canonicalize().expect("folder");
    let elsewhere = tempfile::tempdir().expect("folder");
    let elsewhere = elsewhere.path().canonicalize().expect("folder");
    let app = serve(&["/", "/users", "/tasks"]);
    let stories = serve(&["/"]);
    let data = serve(&[]);
    let search = search(&project);
    let others = [
        listener(700_001, &project, stories.port),
        listener(700_002, &project, data.port),
        listener(700_003, &elsewhere, app.port),
    ];
    assert_eq!(find(&search, &others), None);
    assert_eq!(app.questions.load(Ordering::SeqCst), 0);
    let asked = data.questions.load(Ordering::SeqCst);
    // One that gave no document is not asked at each look.
    assert_eq!(find(&search, &others), None);
    assert_eq!(data.questions.load(Ordering::SeqCst), asked);

    let mut all = others.to_vec();
    all.push(listener(700_004, &project, app.port));
    assert_eq!(find(&search, &all), Some(700_004));
}

#[test]
fn a_server_is_kept_while_it_listens_and_replaced_by_the_next_one() {
    let folder = tempfile::tempdir().expect("folder");
    let project = folder.path().canonicalize().expect("folder");
    let (one, two) = (serve(&["/users"]), serve(&["/users", "/tasks"]));
    let [first, second] = [
        listener(700_001, &project, one.port),
        listener(700_002, &project, two.port),
    ];
    let search = search(&project);
    assert_eq!(find(&search, std::slice::from_ref(&first)), Some(700_001));
    assert_eq!(find(&search, &[first.clone(), second.clone()]), None);
    // It is started again at the same address.
    let again = Listener {
        process: 700_003,
        ..first
    };
    assert_eq!(find(&search, &[again]), Some(700_003));
    assert_eq!(find(&search, &[]), None);
    assert!(search.0.known.lock().expect("known").server.is_none());
    assert_eq!(find(&search, &[second]), Some(700_002));
}

#[test]
fn only_processes_of_the_project_that_are_not_of_dui_are_asked() {
    let folder = tempfile::tempdir().expect("folder");
    let root = folder.path().canonicalize().expect("folder");
    fs::create_dir_all(root.join(".git")).expect("repository");
    let project = root.join("apps/shop");
    fs::create_dir_all(project.join("site")).expect("project");
    let named = |all: &[Listener]| -> Vec<u32> {
        let found = candidates(&project, all);
        found.iter().map(|listener| listener.process).collect()
    };
    let at_root = listener(1, &root, 1);
    let below = listener(2, &project.join("site"), 2);
    let sibling = listener(3, &root.join("apps/shop-admin"), 3);
    let own = listener(std::process::id(), &project, 4);
    let mut started = listener(5, &project, 5);
    started.parent = std::process::id();
    let mut viewer = listener(6, &project, 6);
    viewer.program = "dui".to_owned();
    let mut all = vec![at_root, sibling, own, started, viewer];
    assert!(named(&all).is_empty());
    all.push(below);
    assert!(named(&all).is_empty());
    all.push(listener(7, &project, 7));
    assert_eq!(named(&all), [7]);
}

#[test]
fn discovery_does_not_send_another_origin_or_raw_request_text() {
    let project = tempfile::tempdir().expect("project");
    let project = project.path().canonicalize().expect("folder");
    let app = serve(&["/with%20space"]);
    let routes = [
        "//example.invalid/path",
        "https://example.invalid/",
        "/with space#section",
    ]
    .map(str::to_owned);
    let search = ServerSearch::new(&project, &routes, Servers::default());
    assert_eq!(
        find(&search, &[listener(700_001, &project, app.port)]),
        Some(700_001)
    );
    assert_eq!(app.questions.load(Ordering::SeqCst), 1);
}
