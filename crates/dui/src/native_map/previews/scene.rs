//! Compile one component against dui's own UI primitives, run it, and record every state that
//! its switches reach. The source is trusted: it runs on this machine.
use crate::browserless_execution::run_bounded;
use base64::{Engine, engine::general_purpose::STANDARD};
use regex::Regex;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

const COMPILE: Duration = Duration::from_secs(120);
const OBSERVE: Duration = Duration::from_secs(10);
const STATES: usize = 32;
const SWITCHES: usize = 16;
const PRIMITIVES: [(&str, &str); 4] = [
    (
        "SwiftUI.swift",
        include_str!("../../../../../adapters/source-preview/swift/SwiftUI.swift"),
    ),
    (
        "Runtime.kt",
        include_str!("../../../../../adapters/source-preview/kotlin/Runtime.kt"),
    ),
    (
        "Layout.kt",
        include_str!("../../../../../adapters/source-preview/kotlin/Layout.kt"),
    ),
    (
        "Material.kt",
        include_str!("../../../../../adapters/source-preview/kotlin/Material.kt"),
    ),
];

type Error = String;

/// What a program printed, or why it did not succeed.
fn run(command: &mut Command, budget: Duration) -> Result<String, Error> {
    let name = command.get_program().to_string_lossy().into_owned();
    let output = run_bounded(command, budget, &name).map_err(|error| format!("{name}: {error}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    if output.status.success() {
        return Ok(stdout);
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    Err([stderr.into_owned(), stdout]
        .into_iter()
        .find(|text| !text.is_empty())
        .unwrap_or_else(|| format!("{name}: {}", output.status)))
}

/// A compiled component. Its arguments are the switches to press before it prints its state.
struct Component {
    program: PathBuf,
    args: Vec<PathBuf>,
}

fn compile(source: &Path, entry: &str, dir: &Path) -> Result<Component, Error> {
    let name = Regex::new(r"^[A-Za-z_][A-Za-z_0-9]*(\.[A-Za-z_][A-Za-z_0-9]*)*$")
        .map_err(|error| error.to_string())?;
    if !name.is_match(entry) {
        return Err("Expected a component name, optionally qualified with its package.".into());
    }
    let extension = source.extension().and_then(|extension| extension.to_str());
    let build = match extension {
        Some("swift") => swift,
        Some("kt") => kotlin,
        _ => return Err("Select a .swift or .kt source file.".into()),
    };
    for (name, text) in PRIMITIVES {
        fs::write(dir.join(name), text).map_err(|error| error.to_string())?;
    }
    build(source, entry, dir)
}

fn swift(source: &Path, entry: &str, dir: &Path) -> Result<Component, Error> {
    let swiftc = || {
        let mut command = Command::new("swiftc");
        command.current_dir(dir);
        command
    };
    let version = run(swiftc().arg("--version"), COMPILE)?;
    if !version.to_ascii_lowercase().contains("swift version 6.") {
        return Err("Swift 6 is required.".into());
    }
    run(
        swiftc()
            .args(["-emit-library", "-static", "-emit-module"])
            .args(["-module-name", "SwiftUI"])
            .arg(dir.join("SwiftUI.swift"))
            .args(["-o", "libSwiftUI.a"]),
        COMPILE,
    )?;
    let driver = format!(
        "import SwiftUI\n@main enum DuiPreviewDriver {{ static func main() {{ Preview.run({entry}()) }} }}\n"
    );
    fs::write(dir.join("DuiPreviewDriver.swift"), driver).map_err(|error| error.to_string())?;
    run(
        swiftc()
            .args(["-parse-as-library", "-I"])
            .arg(dir)
            .arg("-L")
            .arg(dir)
            .arg("-lSwiftUI")
            .arg(source)
            .args(["DuiPreviewDriver.swift", "-o", "component"]),
        COMPILE,
    )?;
    Ok(Component {
        program: dir.join("component"),
        args: Vec::new(),
    })
}

fn kotlin(source: &Path, entry: &str, dir: &Path) -> Result<Component, Error> {
    // kotlinc writes its version to stderr on some JVMs.
    let version = run_bounded(Command::new("kotlinc").arg("-version"), COMPILE, "kotlinc");
    let usable = version.is_ok_and(|output| {
        output.status.success()
            && [output.stdout, output.stderr]
                .iter()
                .any(|text| String::from_utf8_lossy(text).contains("kotlinc-jvm 2."))
    });
    if !usable {
        return Err("Kotlin 2 (kotlinc) and a JDK are required.".into());
    }
    let main = format!(
        "fun main(args: Array<String>) = androidx.compose.runtime.Preview.run(args) {{ {entry}() }}\n"
    );
    fs::write(dir.join("DuiPreviewMain.kt"), main).map_err(|error| error.to_string())?;
    run(
        Command::new("kotlinc")
            .current_dir(dir)
            .args(["Runtime.kt", "Layout.kt", "Material.kt"].map(|name| dir.join(name)))
            .arg(source)
            .args(["DuiPreviewMain.kt", "-include-runtime"])
            .args(["-d", "component.jar"]),
        COMPILE,
    )?;
    Ok(Component {
        program: "java".into(),
        args: vec![
            "-cp".into(),
            dir.join("component.jar"),
            "DuiPreviewMainKt".into(),
        ],
    })
}

/// One printed state: the value of every Boolean, and the rows, columns, texts and switches.
#[derive(Debug, PartialEq)]
struct Frame {
    key: String,
    tokens: Vec<Value>,
    switches: usize,
}

fn frame(output: &str) -> Result<Frame, Error> {
    let mut lines = output.lines();
    let key = lines
        .next()
        .and_then(|line| line.strip_prefix("state\t"))
        .filter(|key| key.bytes().all(|value| matches!(value, b'0' | b'1')))
        .ok_or("Missing preview state. Components must keep stdout free.")?;
    let text = |encoded: Option<&str>| {
        STANDARD
            .decode(encoded.unwrap_or_default())
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .map_err(|error| format!("Unsupported preview output: {error}"))
    };
    let mut tokens = Vec::new();
    let mut open = 0_usize;
    let mut switches = 0;
    for line in lines {
        let mut fields = line.split('\t');
        let kind = fields.next().unwrap_or_default();
        let first = fields.next();
        tokens.push(match (kind, first) {
            ("row" | "column", _) => {
                open += 1;
                json!([kind])
            }
            ("end", _) if open > 0 => {
                open -= 1;
                json!([kind])
            }
            ("text", Some(_)) => json!([kind, text(first)?]),
            ("switch", Some(value @ ("0" | "1"))) => {
                switches += 1;
                json!([kind, value == "1", text(fields.next())?])
            }
            _ => return Err(format!("Unsupported preview output: {kind}")),
        });
    }
    if open > 0 {
        return Err("Incomplete layout".into());
    }
    Ok(Frame {
        key: key.to_owned(),
        tokens,
        switches,
    })
}

/// Press every switch in every state. `observe` runs the component with the pressed switches.
fn explore(observe: impl Fn(&[usize]) -> Result<String, Error>) -> Result<Vec<Value>, Error> {
    let mut frames: Vec<(Frame, Vec<usize>)> = Vec::new();
    let mut known = HashMap::<String, usize>::new();
    let mut visit = |path: Vec<usize>, frames: &mut Vec<(Frame, Vec<usize>)>| {
        let frame = frame(&observe(&path)?)?;
        if let Some(&index) = known.get(&frame.key) {
            if frames[index].0.tokens != frame.tokens {
                return Err("The same Boolean state produced different content.".to_owned());
            }
            return Ok(index);
        }
        if frames.len() >= STATES {
            return Err(format!(
                "Source preview exceeded {STATES} reachable states."
            ));
        }
        if frame.switches > SWITCHES {
            return Err(format!(
                "Source preview exceeded {SWITCHES} switches in one state."
            ));
        }
        known.insert(frame.key.clone(), frames.len());
        frames.push((frame, path));
        Ok(frames.len() - 1)
    };
    visit(Vec::new(), &mut frames)?;
    let mut next = Vec::new();
    while next.len() < frames.len() {
        let (frame, path) = &frames[next.len()];
        let (switches, path) = (frame.switches, path.clone());
        let mut targets = Vec::new();
        for switch in 0..switches {
            let mut path = path.clone();
            path.push(switch);
            targets.push(visit(path, &mut frames)?);
        }
        next.push(targets);
    }
    Ok(frames
        .into_iter()
        .zip(next)
        .map(|((frame, _), next)| json!({"tokens":frame.tokens,"next":next}))
        .collect())
}

/// The observed states of a component. `source` names the file, `text` is its content.
pub(super) fn record(
    source: &Path,
    text: &[u8],
    entry: &str,
    digest: &str,
) -> Result<Value, Error> {
    let io = |error: std::io::Error| error.to_string();
    let dir = tempfile::Builder::new()
        .prefix("dui-source-preview-")
        .tempdir()
        .map_err(io)?;
    let root = dir.path().canonicalize().map_err(io)?;
    // The component keeps its own file name, away from the files that dui adds.
    let copy = root.join("source");
    fs::create_dir(&copy).map_err(io)?;
    let copy = copy.join(source.file_name().ok_or("missing file name")?);
    fs::write(&copy, text).map_err(io)?;
    // The folder is gone afterwards and has another name each time.
    let folder = format!("{}/", root.display());
    let local = |reason: Error| reason.replace(&folder, "");
    let component = compile(&copy, entry, &root).map_err(local)?;
    let frames = explore(|path| {
        let mut command = Command::new(&component.program);
        command
            .current_dir(&root)
            .args(&component.args)
            .args(path.iter().map(usize::to_string));
        run(&mut command, OBSERVE)
    })
    .map_err(local)?;
    Ok(json!({"version":1,"entry":entry,"sourceSha256":digest,"frames":frames}))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Print a component with one switch for each Boolean, all off at first.
    fn switches(count: usize, path: &[usize]) -> String {
        let mut state = vec![false; count];
        for &index in path {
            state[index] = !state[index];
        }
        let bit = |on: bool| if on { "1" } else { "0" };
        let key: String = state.iter().map(|on| bit(*on)).collect();
        let rows: String = state
            .iter()
            .map(|on| format!("switch\t{}\tQSAmIEI=\n", bit(*on)))
            .collect();
        format!("state\t{key}\n{rows}")
    }

    #[test]
    fn a_printed_state_becomes_tokens() {
        let read = frame("state\t01\ncolumn\nrow\ntext\tPGI+\r\nswitch\t1\t\nend\nend\n");
        let read = read.expect("frame");
        assert_eq!(read.key, "01");
        assert_eq!(read.switches, 1);
        assert_eq!(
            json!(read.tokens),
            json!([
                ["column"],
                ["row"],
                ["text", "<b>"],
                ["switch", true, ""],
                ["end"],
                ["end"]
            ])
        );
        for (output, reason) in [
            ("", "Missing preview state"),
            ("hello\nstate\t0\n", "Missing preview state"),
            ("state\t2\n", "Missing preview state"),
            ("state\t\nend\n", "Unsupported preview output: end"),
            (
                "state\t\nswitch\t2\t\n",
                "Unsupported preview output: switch",
            ),
            ("state\t\nimage\n", "Unsupported preview output: image"),
            ("state\t\n\nrow\n", "Unsupported preview output: "),
            ("state\t\nrow\n", "Incomplete layout"),
        ] {
            let error = frame(output).expect_err(output);
            assert!(error.contains(reason), "{output:?}: {error}");
        }
    }

    #[test]
    fn every_switch_is_pressed_in_every_state() {
        let frames = explore(|path| Ok(switches(2, path))).expect("states");
        let next: Vec<_> = frames.iter().map(|frame| &frame["next"]).collect();
        assert_eq!(json!(next), json!([[1, 2], [0, 3], [3, 0], [2, 1]]));
        assert_eq!(
            frames[2]["tokens"],
            json!([["switch", false, "A & B"], ["switch", true, "A & B"]])
        );
        assert_eq!(
            explore(|path| Ok(switches(5, path))).map(|all| all.len()),
            Ok(32)
        );
        for (count, reason) in [(6, "32 reachable states"), (17, "16 switches")] {
            let error = explore(|path| Ok(switches(count, path))).expect_err(reason);
            assert!(error.contains(reason), "{error}");
        }
        let error = explore(|path| Ok(format!("state\t\nswitch\t{}\t\n", path.len() % 2)));
        let error = error.expect_err("hidden state");
        assert!(error.contains("different content"), "{error}");
    }
}
