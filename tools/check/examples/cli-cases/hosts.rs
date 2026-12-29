//! The devices, terminal program and servers that dui talks to in these cases.
//!
//! dui accepts a device tool as one program path. A copy of this example named `mock-…` plays
//! that tool and finds its inputs beside itself. Programs that a manifest starts with arguments
//! use the hidden `host` command.
use super::{Case, PathBuf, Result, Value, env, fs, json, string};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{
    collections::BTreeMap,
    ffi::OsString,
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::Path,
    process::{Child, ChildStdin, ChildStdout, Stdio},
    sync::Arc,
    thread,
};

const PNG_29: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
const PNG_39: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

/// Install this program under a device tool's name and return its path.
pub(super) fn install(c: &Case, name: &str) -> Result<PathBuf> {
    let file = c
        .dir
        .path()
        .join(format!("{name}{}", env::consts::EXE_SUFFIX));
    fs::copy(env::current_exe()?, &file)?;
    Ok(file)
}

/// The command a manifest uses to start one of the programs below.
pub(super) fn command(args: &[&str]) -> Result<Value> {
    let program = env::current_exe()?;
    let mut command = vec![super::path(&program), "host"];
    command.extend(args);
    Ok(json!(command))
}

pub(super) fn device(name: &str) -> Result {
    let program = env::current_exe()?;
    let dir = program.parent().ok_or("missing mock directory")?;
    let args: Vec<_> = env::args().skip(1).collect();
    match name {
        "mock-adb" => adb(dir, &args),
        "mock-simctl" => simctl(dir, &args),
        "mock-ios-tree" => ios_tree(dir),
        // Records a call that must not happen.
        "mock-spy" => {
            let mut log = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(dir.join("spy.log"))?;
            writeln!(log, "called: {}", args.join(" "))?;
            std::process::exit(1)
        }
        _ => Err(format!("unknown mock {name}").into()),
    }
}

fn revised(dir: &Path, source: &str) -> Result<bool> {
    Ok(fs::read_to_string(dir.join("project").join(source))?.contains("Pay $39"))
}
fn opened(dir: &Path) -> Result<String> {
    let state = dir.join("state.txt");
    Ok(if state.try_exists()? {
        fs::read_to_string(state)?
    } else {
        "app://home".into()
    })
}
fn pay_label(revised: bool) -> &'static str {
    if revised { "Pay $39" } else { "Pay $29" }
}
fn screenshot(revised: bool) -> Result<Vec<u8>> {
    Ok(STANDARD.decode(if revised { PNG_39 } else { PNG_29 })?)
}

fn adb(dir: &Path, args: &[String]) -> Result {
    let mut out = std::io::stdout().lock();
    let joined = args.join(" ");
    if args.first().is_some_and(|arg| arg == "devices") {
        write!(out, "List of devices attached\nemulator-5554\tdevice\n")?;
    } else if joined.contains("am start") {
        let link = args.iter().position(|arg| arg == "-d");
        let link = link.and_then(|at| args.get(at + 1));
        fs::write(
            dir.join("state.txt"),
            link.map_or("app://home", String::as_str),
        )?;
    } else if joined.contains("screencap -p") {
        out.write_all(&screenshot(revised(dir, "MainScreen.kt")?)?)?;
    } else if joined.contains("uiautomator dump") {
        let node = |index: u8, text: &str, id: &str, class: &str, clickable: bool, bounds: &str| {
            format!(
                r#"<node index="{index}" text="{text}" resource-id="com.example.shop:id/{id}" class="android.widget.{class}" package="com.example.shop" clickable="{clickable}" enabled="true" bounds="{bounds}""#
            )
        };
        let children = if opened(dir)?.contains("checkout") {
            let label = pay_label(revised(dir, "MainScreen.kt")?);
            format!(
                "    {} />\n    {} />\n",
                node(
                    0,
                    "Checkout",
                    "title",
                    "TextView",
                    false,
                    "[48,120][640,200]"
                ),
                node(1, label, "pay_btn", "Button", true, "[48,2100][1032,2244]"),
            )
        } else {
            format!(
                "    {} />\n",
                node(
                    0,
                    "Shop Home",
                    "home_title",
                    "TextView",
                    false,
                    "[48,120][640,200]"
                ),
            )
        };
        write!(
            out,
            "<?xml version='1.0' encoding='UTF-8' standalone='yes' ?>\n<hierarchy rotation=\"0\">\n  {}>\n{children}  </node>\n</hierarchy>",
            node(0, "", "root", "FrameLayout", false, "[0,0][1080,2400]"),
        )?;
    }
    Ok(())
}

fn simctl(dir: &Path, args: &[String]) -> Result {
    let arg = |index: usize| args.get(index).map(String::as_str);
    if arg(0) == Some("list") {
        print!(
            "{}",
            json!({"devices":{"com.apple.CoreSimulator.SimRuntime.iOS-18-4":[
                {"udid":"SIM-IPHONE-16-PRO","name":"iPhone 16 Pro","state":"Booted","isAvailable":true}
            ]}})
        );
    } else if arg(0) == Some("openurl") {
        fs::write(dir.join("state.txt"), arg(2).unwrap_or("app://home"))?;
    } else if arg(0) == Some("io") && arg(2) == Some("screenshot") {
        fs::write(
            arg(3).ok_or("missing screenshot path")?,
            screenshot(revised(dir, "CheckoutView.swift")?)?,
        )?;
    }
    Ok(())
}

fn ios_tree(dir: &Path) -> Result {
    let text = |id: &str, label: &str| {
        json!({"type":"XCUIElementTypeStaticText","AXUniqueId":id,"AXLabel":label,
            "frame":{"x":16,"y":80,"width":200,"height":28}})
    };
    let children = if opened(dir)?.contains("checkout") {
        let label = pay_label(revised(dir, "CheckoutView.swift")?);
        json!([text("title", "Checkout"),
            {"type":"XCUIElementTypeButton","AXUniqueId":"pay_btn","AXLabel":label,"enabled":true,
             "frame":{"x":16,"y":740,"width":361,"height":50}}])
    } else {
        json!([text("home_title", "iOS Home")])
    };
    print!(
        "{}",
        json!({"type":"Application","frame":{"x":0,"y":0,"width":393,"height":852},"children":children})
    );
    Ok(())
}

pub(super) fn application(args: &[OsString]) -> Result {
    match args.first().and_then(|arg| arg.to_str()) {
        Some("auth") => serve_command(super::auth::page_for_headline),
        Some("next") => serve_command(super::next::page),
        Some("terminal") => super::terminal::application(),
        Some("web") => serve_command(super::web::command_page),
        Some("reliability") => serve_command(super::reliability::page),
        Some("touch") => Ok(fs::write(args.get(1).ok_or("missing marker")?, "ran")?),
        _ => Err(format!("unknown host {args:?}").into()),
    }
}

#[derive(Default)]
pub(super) struct Request {
    pub method: String,
    pub path: String,
    /// Names are in lower case.
    pub headers: BTreeMap<String, String>,
    pub body: Vec<u8>,
}
impl Request {
    pub fn header(&self, name: &str) -> &str {
        self.headers.get(name).map_or("", String::as_str)
    }
}
pub(super) struct Page {
    pub status: u16,
    pub headers: Vec<(&'static str, String)>,
    pub body: String,
}
impl Page {
    pub fn new(status: u16, kind: &str, body: impl Into<String>) -> Self {
        Self {
            status,
            headers: vec![("content-type", kind.into())],
            body: body.into(),
        }
    }
    pub fn html(status: u16, body: impl Into<String>) -> Self {
        Self::new(status, "text/html; charset=utf-8", body)
    }
    pub fn json(status: u16, body: &Value) -> Self {
        Self::new(status, "application/json", body.to_string())
    }
    pub fn with(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.headers.push((name, value.into()));
        self
    }
}

/// Serve on the port that dui assigns to a started command.
fn serve_command(page: fn(&Request) -> Page) -> Result {
    let port: u16 = env::var("PORT")?.parse()?;
    serve(&TcpListener::bind((Ipv4Addr::LOCALHOST, port))?, page)
}
/// Serve a local origin until this process ends.
pub(super) fn origin(page: impl Fn(&Request) -> Page + Send + Sync + 'static) -> Result<String> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let origin = format!("http://{}", listener.local_addr()?);
    thread::spawn(move || {
        if let Err(error) = serve(&listener, page) {
            eprintln!("test server: {error}");
        }
    });
    Ok(origin)
}
/// A local port that no program uses now.
pub(super) fn free_port() -> Result<u16> {
    Ok(TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?
        .local_addr()?
        .port())
}
fn serve(
    listener: &TcpListener,
    page: impl Fn(&Request) -> Page + Send + Sync + 'static,
) -> Result {
    let page = Arc::new(page);
    for stream in listener.incoming() {
        let stream = stream?;
        let page = Arc::clone(&page);
        // Chrome opens connections before it needs them, so none may hold up another.
        thread::spawn(move || {
            // A closed tab ends its own connection. The page assertions report real failures.
            let _ = respond(stream, &*page);
        });
    }
    Ok(())
}
fn respond(mut stream: TcpStream, page: &impl Fn(&Request) -> Page) -> std::io::Result<()> {
    let Some(request) = request(&stream)? else {
        return Ok(());
    };
    let reply = page(&request);
    let mut head = format!("HTTP/1.1 {} Test\r\n", reply.status);
    for (name, value) in &reply.headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    if reply.status != 204 {
        head.push_str(&format!("content-length: {}\r\n", reply.body.len()));
    }
    let body = if request.method == "HEAD" {
        ""
    } else {
        &reply.body
    };
    write!(stream, "{head}connection: close\r\n\r\n{body}")
}
fn request(reader: impl Read) -> std::io::Result<Option<Request>> {
    let mut reader = BufReader::new(reader);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut first = line.split(' ');
    let (Some(method), Some(path)) = (first.next(), first.next()) else {
        return Ok(None);
    };
    let mut request = Request {
        method: method.to_owned(),
        path: path.to_owned(),
        ..Request::default()
    };
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 || line.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            request
                .headers
                .insert(name.to_ascii_lowercase(), value.trim().to_owned());
        }
    }
    let length = request.header("content-length").parse().unwrap_or(0);
    reader.take(length).read_to_end(&mut request.body)?;
    Ok(Some(request))
}

/// One `dui mcp` process that answers several calls.
pub(super) struct Mcp {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    next: u64,
}
impl Mcp {
    pub fn open(c: &Case) -> Result<Self> {
        let mut child = c
            .command(&[], &["mcp"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let input = child.stdin.take().ok_or("MCP stdin")?;
        let output = BufReader::new(child.stdout.take().ok_or("MCP stdout")?);
        let mut session = Self {
            child,
            input,
            output,
            next: 1,
        };
        session.request(
            "initialize",
            json!({"protocolVersion":"2025-06-18","capabilities":{},
                "clientInfo":{"name":"dui-check","version":"0.0.1"}}),
        )?;
        Ok(session)
    }
    fn request(&mut self, method: &str, params: Value) -> Result<Value> {
        let id = self.next;
        self.next += 1;
        writeln!(
            self.input,
            "{}",
            json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})
        )?;
        let mut line = String::new();
        self.output.read_line(&mut line)?;
        let mut reply: Value = serde_json::from_str(&line)?;
        ensure!(reply.get("error").is_none(), "MCP {method}: {reply}");
        ensure!(reply["result"].is_object(), "MCP {method}: {reply}");
        Ok(reply["result"].take())
    }
    /// Whether the tool failed, and its JSON content.
    pub fn call(&mut self, name: &str, arguments: Value) -> Result<(bool, Value)> {
        let result = self.request("tools/call", json!({"name":name,"arguments":arguments}))?;
        let content = serde_json::from_str(string(&result["content"][0]["text"]))?;
        Ok((result["isError"] == true, content))
    }
}
impl Drop for Mcp {
    fn drop(&mut self) {
        if let Err(error) = super::stop(&mut self.child) {
            eprintln!("cannot stop dui mcp: {error}");
        }
    }
}

/// Call one MCP tool over standard input and return its JSON content.
pub(super) fn mcp(c: &Case, name: &str, arguments: Value) -> Result<Value> {
    let mut child = std::process::Command::new(&c.binary)
        .arg("mcp")
        .env("HOME", c.dir.path().join("home"))
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()?;
    let request = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":arguments}});
    writeln!(child.stdin.take().ok_or("MCP stdin")?, "{request}")?;
    let output = child.wait_with_output()?;
    ensure!(output.status.success(), "MCP {}", output.status);
    let reply: Value = serde_json::from_slice(&output.stdout)?;
    let result = &reply["result"];
    assert_eq!(result["isError"], false, "{result}");
    Ok(serde_json::from_str(string(&result["content"][0]["text"]))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_keep_the_route_headers_and_body() {
        let text = "POST /api/me?x=1 HTTP/1.1\r\nAuthorization: Bearer ok\r\nContent-Length: 2\r\n\r\n{}more";
        let found = request(text.as_bytes()).expect("read").expect("request");
        assert_eq!(found.path, "/api/me?x=1");
        assert_eq!(found.method, "POST");
        assert_eq!(found.header("authorization"), "Bearer ok");
        assert_eq!(found.header("cookie"), "");
        assert_eq!(found.body, b"{}");
        assert!(request(&b""[..]).expect("idle connection").is_none());
    }

    #[test]
    fn the_two_device_screenshots_differ() {
        let [before, after] = [false, true].map(|revised| screenshot(revised).expect("PNG"));
        assert_ne!(before, after);
        for bytes in [before, after] {
            assert_eq!(crate::png_size(&bytes).expect("header"), (1, 1));
        }
    }
}
