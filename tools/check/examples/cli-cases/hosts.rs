//! The devices, terminal program and servers that dui talks to in these cases.
//!
//! dui accepts a device tool as one program path. A copy of this example named `mock-…` plays
//! that tool and finds its inputs beside itself. Programs that a manifest starts with arguments
//! use the hidden `host` command.
use super::{Case, PathBuf, Result, Value, env, fs, json, string};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{
    ffi::OsString,
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::Path,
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
        Some("terminal") => super::terminal::application(),
        Some("web") => serve_command(super::web::command_page),
        Some("reliability") => serve_command(super::reliability::page),
        Some("touch") => Ok(fs::write(args.get(1).ok_or("missing marker")?, "ran")?),
        _ => Err(format!("unknown host {args:?}").into()),
    }
}

pub(super) struct Request {
    pub path: String,
    pub authorization: Option<String>,
}
pub(super) struct Page {
    pub status: u16,
    pub kind: &'static str,
    pub body: String,
}
impl Page {
    pub fn html(status: u16, body: impl Into<String>) -> Self {
        Self {
            status,
            kind: "text/html; charset=utf-8",
            body: body.into(),
        }
    }
}
type Handler = fn(&Request) -> Page;

/// Serve on the port that dui assigns to a started command.
fn serve_command(page: Handler) -> Result {
    let port: u16 = env::var("PORT")?.parse()?;
    serve(&TcpListener::bind((Ipv4Addr::LOCALHOST, port))?, page)
}
/// Serve a local origin until this process ends.
pub(super) fn origin(page: Handler) -> Result<String> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let origin = format!("http://{}", listener.local_addr()?);
    thread::spawn(move || {
        if let Err(error) = serve(&listener, page) {
            eprintln!("test server: {error}");
        }
    });
    Ok(origin)
}
fn serve(listener: &TcpListener, page: Handler) -> Result {
    for stream in listener.incoming() {
        let stream = stream?;
        // Chrome opens connections before it needs them, so none may hold up another.
        thread::spawn(move || {
            // A closed tab ends its own connection. The page assertions report real failures.
            let _ = respond(stream, page);
        });
    }
    Ok(())
}
fn respond(mut stream: TcpStream, page: Handler) -> std::io::Result<()> {
    let Some(request) = request(BufReader::new(&stream))? else {
        return Ok(());
    };
    let Page { status, kind, body } = page(&request);
    write!(
        stream,
        "HTTP/1.1 {status} Test\r\ncontent-type: {kind}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    )
}
fn request(reader: impl Read) -> std::io::Result<Option<Request>> {
    let mut lines = BufReader::new(reader).lines();
    let Some(first) = lines.next().transpose()? else {
        return Ok(None);
    };
    let Some(path) = first.split(' ').nth(1).map(str::to_owned) else {
        return Ok(None);
    };
    let mut authorization = None;
    for line in lines {
        let line = line?;
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("authorization")
        {
            authorization = Some(value.trim().to_owned());
        }
    }
    Ok(Some(Request {
        path,
        authorization,
    }))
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
    fn requests_keep_the_route_and_authorization() {
        let text = "GET /api/me?x=1 HTTP/1.1\r\nHost: a\r\nAuthorization: Bearer ok\r\n\r\n";
        let found = request(text.as_bytes()).expect("read").expect("request");
        assert_eq!(found.path, "/api/me?x=1");
        assert_eq!(found.authorization.as_deref(), Some("Bearer ok"));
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
