use crate::Result;
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{Read, Seek, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use tempfile::TempDir;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transport {
    Cli,
    Mcp,
}

pub struct Fixture {
    home: TempDir,
    root: PathBuf,
    binary: PathBuf,
    pub project: PathBuf,
    pub capture: PathBuf,
    pub commit: String,
}

impl Fixture {
    pub fn prepare() -> Result<Self> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()?;
        let binary = env::var_os("DUI_BIN")
            .map(PathBuf::from)
            .unwrap_or_else(|| root.join("target/debug/dui"))
            .canonicalize()?;
        let home = tempfile::Builder::new().prefix("dui-inspect-").tempdir()?;
        let project = home.path().join("project");
        let capture = home.path().join("capture");
        let replay = root.join("fixtures/replay");
        fs::create_dir(&project)?;
        let files = [
            "index.html",
            "tsconfig.json",
            "dui.json",
            "package.json",
            "package-lock.json",
        ];
        for name in files {
            fs::copy(replay.join(name), project.join(name))?;
        }
        fs::copy(
            root.join("scripts/fixtures/inspect.tsx"),
            project.join("main.tsx"),
        )?;
        #[cfg(unix)]
        std::os::unix::fs::symlink(replay.join("node_modules"), project.join("node_modules"))?;
        #[cfg(windows)]
        std::os::windows::fs::symlink_dir(
            replay.join("node_modules"),
            project.join("node_modules"),
        )?;
        let git = |args: &[&str]| -> Result<String> {
            let out = Command::new("git")
                .current_dir(&project)
                .env("HOME", home.path())
                .args(args)
                .output()?;
            if !out.status.success() {
                return Err(
                    format!("git {args:?}: {}", String::from_utf8_lossy(&out.stderr)).into(),
                );
            }
            Ok(String::from_utf8(out.stdout)?.trim().to_owned())
        };
        git(&["init", "--quiet"])?;
        git(&["add", "main.tsx"]
            .into_iter()
            .chain(files)
            .collect::<Vec<_>>())?;
        git(&[
            "-c",
            "user.name=dui fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-qm",
            "fixture",
        ])?;
        let commit = git(&["rev-parse", "HEAD"])?;
        let fixture = Self {
            home,
            root,
            binary,
            project,
            capture,
            commit,
        };
        let out = fixture
            .command()
            .arg("run")
            .arg(&fixture.project)
            .arg(fixture.project.join("dui.json"))
            .arg(&fixture.capture)
            .output()?;
        if !matches!(out.status.code(), Some(0 | 5)) {
            return Err(format!("dui run: {out:?}").into());
        }
        Ok(fixture)
    }

    fn command(&self) -> Command {
        let mut cmd = Command::new(&self.binary);
        cmd.current_dir(&self.root).env("HOME", self.home.path());
        cmd
    }

    pub fn call(
        &self,
        name: &str,
        args: &Value,
        via: Transport,
        reason: Option<&str>,
    ) -> Result<Value> {
        let mut cmd = self.command();
        if via == Transport::Mcp {
            let mut input = tempfile::tempfile()?;
            let request = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":args}});
            writeln!(input, "{request}")?;
            input.rewind()?;
            cmd.arg("mcp").stdin(input);
        } else {
            cmd.arg(name).stdin(Stdio::null());
            match name {
                "inspect" => {
                    cmd.arg(args["directory"].as_str().ok_or("missing directory")?)
                        .arg(args["selection"].to_string());
                }
                "live" => {
                    cmd.arg(args.to_string());
                }
                "history" => {}
                _ => return Err("unknown command".into()),
            }
        }
        // Avoid blocking on full pipes while enforcing the live request deadline.
        let mut stdout = tempfile::tempfile()?;
        let mut stderr = tempfile::tempfile()?;
        let mut child = cmd
            .stdout(stdout.try_clone()?)
            .stderr(stderr.try_clone()?)
            .spawn()?;
        let start = Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait()? {
                break status;
            }
            if start.elapsed() >= Duration::from_secs(120) {
                let _ = child.kill();
                child.wait()?;
                return Err(format!("{via:?} {name} timed out after 120 s").into());
            }
            thread::sleep(Duration::from_millis(2));
        };
        stdout.rewind()?;
        let mut output = String::new();
        stdout.read_to_string(&mut output)?;
        decode(&output, status.code(), via, reason).map_err(|error| {
            let mut log = String::new();
            let _ = stderr
                .rewind()
                .and_then(|()| stderr.read_to_string(&mut log));
            format!("{via:?} {name} {}: {error}\n{output}\n{log}", args["op"]).into()
        })
    }
}

fn decode(
    output: &str,
    status: Option<i32>,
    via: Transport,
    reason: Option<&str>,
) -> Result<Value> {
    let expected = if via == Transport::Cli && reason.is_some() {
        2
    } else {
        0
    };
    if status != Some(expected) {
        return Err(format!("expected exit {expected}, got {status:?}").into());
    }
    let decoded: Value = serde_json::from_str(output)?;
    let body = if via == Transport::Mcp {
        let result = &decoded["result"];
        if result["isError"] != reason.is_some() {
            return Err("unexpected MCP error flag".into());
        }
        serde_json::from_str(
            result["content"][0]["text"]
                .as_str()
                .ok_or("missing MCP content")?,
        )?
    } else {
        decoded
    };
    if let Some(reason) = reason
        && body["reason"] != reason
    {
        return Err(format!("expected rejection {reason}").into());
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn successful_inspection_preserves_typed_values_and_requires_mcp_content() -> Result {
        let cli = r#"{"controls":[{"value":false},{"value":"edit"},{"value":null}]}"#;
        let mcp = json!({"result":{"isError":false,"content":[{"text":cli}]}});
        assert_eq!(
            decode(cli, Some(0), Transport::Cli, None)?,
            decode(&mcp.to_string(), Some(0), Transport::Mcp, None)?
        );
        assert!(
            decode(
                r#"{"result":{"isError":false}}"#,
                Some(0),
                Transport::Mcp,
                None
            )
            .is_err()
        );
        assert!(decode(cli, None, Transport::Cli, None).is_err());
        Ok(())
    }

    #[test]
    fn equivalent_rejections_require_distinct_exit_codes_and_matching_reason() -> Result {
        let body = json!({"reason":"invalid-value"});
        let cli = body.to_string();
        let mut mcp = json!({"result":{"isError":true,"content":[{"text":cli}]}});
        let reason = Some("invalid-value");
        assert_eq!(
            decode(&cli, Some(2), Transport::Cli, reason)?,
            decode(&mcp.to_string(), Some(0), Transport::Mcp, reason)?
        );
        assert!(decode(&cli, Some(0), Transport::Cli, reason).is_err());
        assert!(decode(&cli, Some(2), Transport::Cli, Some("read-only")).is_err());
        assert!(decode(&mcp.to_string(), Some(2), Transport::Mcp, reason).is_err());
        mcp["result"]["isError"] = json!(false);
        assert!(decode(&mcp.to_string(), Some(0), Transport::Mcp, reason).is_err());
        mcp["result"]["content"][0]["text"] = json!("bad");
        assert!(decode(&mcp.to_string(), Some(0), Transport::Mcp, None).is_err());
        Ok(())
    }
}
