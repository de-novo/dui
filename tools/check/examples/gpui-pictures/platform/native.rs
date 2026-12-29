//! The converters of the native inputs, which run behind Node: they take live objects and
//! callbacks of JavaScript. The host is the one of the native-map checks. A line of calls gives
//! a line of replies.
use super::{
    Result,
    json::{Json, obj, parse},
};
use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::Mutex,
};

struct Host {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

pub struct Native<'a> {
    repo: &'a Path,
    host: Mutex<Option<Host>>,
}

/// One call by its name or by `file#export` from the root of the repository.
pub fn call(name: &str, args: impl Into<Json>) -> Json {
    Json::Arr(vec![name.into(), args.into()])
}

/// An argument that is not given, before another one that is.
pub fn missing() -> Json {
    obj! { "$undefined" => true }
}

/// The reply to an earlier call of the same line.
pub fn reply(at: usize) -> Json {
    obj! { "$reply" => [at] }
}

impl<'a> Native<'a> {
    pub fn new(repo: &'a Path) -> Self {
        let host = Mutex::new(None);
        Native { repo, host }
    }

    fn start(&self) -> Result<Host> {
        let mut child = Command::new("node")
            .current_dir(self.repo)
            .arg("adapters/native-map/widget-proofs.mts")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let input = child.stdin.take().ok_or("the converters take no input")?;
        let output = child.stdout.take().ok_or("the converters give no output")?;
        Ok(Host {
            child,
            input,
            output: BufReader::new(output),
        })
    }

    pub fn batch(&self, calls: Vec<Json>) -> Result<Vec<Json>> {
        let count = calls.len();
        let mut host = self.host.lock().map_err(|_| "the converters broke off")?;
        if host.is_none() {
            *host = Some(self.start()?);
        }
        let Some(host) = host.as_mut() else {
            return Err("the converters did not start".into());
        };
        writeln!(host.input, "{}", Json::Arr(calls).text())?;
        host.input.flush()?;
        let mut line = String::new();
        if host.output.read_line(&mut line)? == 0 {
            let status = host.child.wait()?;
            return Err(format!(
                "the converters ended with {status}; run npm run build:native-map first"
            )
            .into());
        }
        let Json::Arr(replies) = parse(&line)? else {
            return Err("the converters gave no list".into());
        };
        if replies.len() != count {
            return Err("the converters gave another number of replies".into());
        }
        let told = |reply: Json| {
            if reply["$undefined"].truthy() {
                Json::Absent
            } else {
                reply
            }
        };
        Ok(replies.into_iter().map(told).collect())
    }

    pub fn ask(&self, name: &str, args: impl Into<Json>) -> Result<Json> {
        let mut replies = self.batch(vec![call(name, args)])?;
        replies.pop().ok_or_else(|| "no reply".into())
    }
}

impl Drop for Native<'_> {
    fn drop(&mut self) {
        let host = self.host.get_mut().ok().and_then(Option::take);
        if let Some(Host {
            mut child, input, ..
        }) = host
        {
            drop(input);
            // It ends with its input. Its last reply was read already.
            let _ = child.wait();
        }
    }
}
