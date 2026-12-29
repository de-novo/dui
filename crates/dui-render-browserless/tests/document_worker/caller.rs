//! A page that is loaded once ends when its caller is gone, also when it computes without an end.
use std::{
    fs,
    io::{ErrorKind, Read},
    net::{TcpListener, TcpStream},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const LIMIT: Duration = Duration::from_secs(20);

/// The program that the `dui` binary carries. The CLI ends its workers itself; here nobody does.
const WORKER: &str = include_str!(concat!(env!("OUT_DIR"), "/browserless-worker.js"));

/// Leaves nothing behind when the test fails.
struct Running(String);
impl Drop for Running {
    fn drop(&mut self) {
        let _ = Command::new("kill")
            .args(["-9", &self.0])
            .stderr(Stdio::null())
            .status();
    }
}

/// The first connection. A worker that never starts must not hold up the test.
fn accept(lifeline: &TcpListener) -> TcpStream {
    lifeline.set_nonblocking(true).expect("lifeline");
    let start = Instant::now();
    loop {
        match lifeline.accept() {
            Ok((line, _)) => {
                line.set_nonblocking(false).expect("connection");
                return line;
            }
            Err(error) => assert_eq!(error.kind(), ErrorKind::WouldBlock),
        }
        assert!(start.elapsed() < LIMIT, "the worker did not start");
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_page_without_a_server_ends_with_its_caller() {
    let folder = tempfile::tempdir().expect("scratch");
    let root = folder.path().canonicalize().expect("root");
    fs::create_dir(root.join("runtime")).expect("runtime");
    for (name, content) in [
        ("runtime/worker.js", WORKER),
        ("runtime/xhr-sync-worker.js", ""),
        ("index.html", "<!doctype html><script>for (;;);</script>"),
        ("state.json", "{}"),
    ] {
        fs::write(root.join(name), content).expect("file");
    }
    // The worker holds this connection for as long as it lives.
    let lifeline = TcpListener::bind("127.0.0.1:0").expect("lifeline");
    let port = lifeline.local_addr().expect("address").port();
    let hold = format!(
        "data:text/javascript,import net from 'node:net'; await new Promise((go) => {{ \
         const line = net.connect({port}, '127.0.0.1', \
         () => line.write(process.pid + ';', go)); }});"
    );
    // The shell is the caller. It waits, so that it stays the parent of the worker.
    let mut caller = Command::new("sh")
        .args(["-c", r#""$@" & wait"#, "caller", "node"])
        .args(["--experimental-vm-modules", "--import", &hold])
        .arg(root.join("runtime/worker.js"))
        .arg("--html")
        .arg(root.join("index.html"))
        .arg("--root")
        .arg(&root)
        .arg("--document-scripts")
        .arg("--state-json")
        .arg(root.join("state.json"))
        .arg("--out")
        .arg(root.join("out.json"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("caller");
    let mut line = accept(&lifeline);
    let mut id = String::new();
    let mut byte = [0];
    while line.read_exact(&mut byte).is_ok() && byte != *b";" {
        id.push(char::from(byte[0]));
    }
    let _worker = Running(id);
    // By now it computes: a page that starts would have ended for another reason.
    line.set_read_timeout(Some(Duration::from_millis(1500)))
        .expect("patience");
    let kind = line.read(&mut byte).map_err(|error| error.kind());
    assert!(
        matches!(kind, Err(ErrorKind::WouldBlock | ErrorKind::TimedOut)),
        "the page ended before its caller: {kind:?}"
    );
    assert!(!root.join("out.json").exists(), "the page came to an end");
    caller.kill().expect("end the caller");
    caller.wait().expect("caller");
    line.set_read_timeout(Some(LIMIT)).expect("patience");
    // A killed process closes the connection, or resets it.
    match line.read(&mut byte) {
        Ok(read) => assert_eq!(read, 0),
        Err(error) => assert_eq!(error.kind(), ErrorKind::ConnectionReset),
    }
}
