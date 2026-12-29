use crate::Result;
use serde_json::Value;
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::Duration,
};
use url::Url;

struct Files {
    entry: PathBuf,
    root: PathBuf,
    types: Value,
}
impl Files {
    fn resolve(&self, request: &str) -> Option<PathBuf> {
        let mut url = Url::parse("file:///").ok()?.join(request).ok()?;
        url.set_query(None);
        let path = url.to_file_path().ok()?;
        if path == Path::new("/") {
            return Some(self.entry.clone());
        }
        let target = self
            .root
            .join(path.strip_prefix("/").ok()?)
            .canonicalize()
            .ok()?;
        (target.starts_with(&self.root) && target.is_file()).then_some(target)
    }
    fn serve(&self, mut stream: TcpStream) -> Result {
        stream.set_read_timeout(Some(Duration::from_secs(2)))?;
        stream.set_write_timeout(Some(Duration::from_secs(5)))?;
        let mut input = BufReader::new((&stream).take(65536));
        let mut line = String::new();
        input.read_line(&mut line)?;
        let target = line
            .split_whitespace()
            .nth(1)
            .and_then(|path| self.resolve(path));
        loop {
            line.clear();
            if input.read_line(&mut line)? == 0 || line.trim().is_empty() {
                break;
            }
        }
        let Some(path) = target else {
            stream.write_all(b"HTTP/1.1 404 Not Found\r\nConnection: close\r\nContent-Length: 9\r\n\r\nnot found")?;
            return Ok(());
        };
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let mime = self.types["extensions"][format!(".{ext}")]
            .as_str()
            .unwrap_or("application/octet-stream");
        let mut file = fs::File::open(path)?;
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
            file.metadata()?.len()
        )?;
        std::io::copy(&mut file, &mut stream)?;
        Ok(())
    }
}

pub fn with_html<T>(
    html: &Path,
    root: Option<&Path>,
    run: impl FnOnce(&str) -> Result<T>,
) -> Result<T> {
    let entry = html.canonicalize()?;
    if !entry.is_file() {
        return Err("expected an HTML file".into());
    }
    let root = root
        .unwrap_or(entry.parent().ok_or("missing entry directory")?)
        .canonicalize()?;
    if !root.is_dir() {
        return Err("expected a directory for --root".into());
    }
    let relative = entry
        .strip_prefix(&root)
        .map_err(|_| "HTML file must be inside --root")?;
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let mut url = Url::parse(&format!("http://{}/", listener.local_addr()?))?;
    if relative != Path::new("index.html") {
        let mut segments = url.path_segments_mut().map_err(|_| "invalid local URL")?;
        for part in relative {
            segments.push(part.to_str().ok_or("invalid UTF-8 path")?);
        }
    }
    let files = Files {
        entry,
        root,
        types: serde_json::from_str(include_str!(
            "../../../../rules/served-content-types.v1.json"
        ))?,
    };
    listener.set_nonblocking(true)?;
    let (stop, receiver) = mpsc::channel::<()>();
    thread::scope(|scope| {
        scope.spawn(move || {
            loop {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let _ = files.serve(stream);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                    Err(_) => break,
                }
                if !matches!(
                    receiver.recv_timeout(Duration::from_millis(1)),
                    Err(mpsc::RecvTimeoutError::Timeout)
                ) {
                    break;
                }
            }
        });
        let answer = run(url.as_str());
        drop(stop);
        answer
    })
}

#[test]
fn nested_resources_mime_and_containment() -> Result {
    let stage = tempfile::tempdir()?;
    let root = stage.path().join("site");
    fs::create_dir_all(root.join("a b"))?;
    let html = root.join("a b/index.html");
    fs::write(&html, "entry")?;
    fs::write(root.join("sheet.CSS"), "body{}")?;
    let outside = stage.path().join("outside");
    fs::write(&outside, "private")?;
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside, root.join("other"))?;
    with_html(&html, Some(&root), |entry| {
        let url = Url::parse(entry)?;
        assert_eq!(url.path(), "/a%20b/index.html");
        let fetch = |path: &str| -> Result<String> {
            let mut conn = TcpStream::connect(("127.0.0.1", url.port().ok_or("missing port")?))?;
            write!(conn, "GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n")?;
            let mut s = String::new();
            conn.read_to_string(&mut s)?;
            Ok(s)
        };
        assert!(fetch(url.path())?.ends_with("entry"));
        assert!(fetch("/")?.ends_with("entry"));
        assert!(fetch("/sheet.CSS?x=1")?.contains("Content-Type: text/css"));
        for path in ["/missing", "/other", "/..%2Foutside"] {
            assert!(fetch(path)?.starts_with("HTTP/1.1 404"));
        }
        Ok(())
    })
}
