//! One source edit. The CLI supplies the syntax proof and a fresh, uncached map.
mod file;

use dui_core::source_model::{Expr, Node, SourceModel};
use dui_ports::{Reply, failure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    ops::Range,
    path::{Path, PathBuf},
};

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn verify(
    model: SourceModel,
    entry: &str,
    hash: &str,
    start: usize,
    text: &str,
) -> Result<Value, String> {
    if !model
        .files
        .iter()
        .any(|f| f.path == entry && f.sha256 == hash)
    {
        return Err("source changed during mapping".into());
    }
    let mut pending: Vec<_> = model.components.iter().map(|c| &c.root).collect();
    let mut location = None;
    while let Some(node) = pending.pop() {
        if let Node::Text(t) = node
            && t.location.file == entry
            && t.location.start as usize == start
            && t.location.end as usize == start + text.len()
            && matches!(t.parts.as_slice(), [Expr::Literal { value }] if value == text)
        {
            if location.is_some() {
                return Err("ambiguous source model location".into());
            }
            location = Some(&t.location);
        }
        pending.extend(node.children());
    }
    let location = location.ok_or("no matching source model literal")?;
    Ok(json!({"location":location,"sha256":hash,"text":text}))
}

// The syntax tree must still confirm a single text node on both sides.
fn plain(s: &str) -> bool {
    s.trim() == s
        && s.chars().all(|c| {
            c.is_alphanumeric()
                || c == ' '
                || (c.is_ascii_punctuation() && !matches!(c, '<' | '>' | '&' | '{' | '}'))
                || "，。！？、：；（）“”‘’…–—".contains(c)
        })
}

fn mapped_range(target: &Value, hash: &str) -> Result<Range<usize>, &'static str> {
    if target.as_object().map(|o| o.len()) != Some(3) || target["sha256"].as_str() != Some(hash) {
        return Err("invalid or stale source target");
    }
    let offset = |key: &str| {
        target[key]
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or("invalid byte offset")
    };
    Ok(offset("start")?..offset("end")?)
}

fn invalid(reason: &str) -> (u8, Value) {
    let (code, mut error) = failure(2, reason);
    error["written"] = json!(false);
    (code, error)
}

struct Request<'a> {
    /// The token of the preview to apply; without one the request is a preview.
    token: Option<&'a str>,
    project: PathBuf,
    entry: &'a str,
    before: &'a str,
    after: &'a str,
    target: Option<&'a Value>,
}

fn request(args: &Value) -> Result<Request<'_>, (u8, Value)> {
    let field = |key: &str| {
        args[key]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| invalid(&format!("expected {key}")))
    };
    let token = match field("op")? {
        "preview" => None,
        "apply" => Some(field("token")?),
        _ => return Err(invalid("expected preview or apply")),
    };
    let project = Path::new(field("project")?)
        .canonicalize()
        .map_err(|e| invalid(&e.to_string()))?;
    let entry = field("entry")?;
    let before = field("before")?;
    let after = field("after")?;
    let target = args.get("target");
    if args.as_object().map(|o| o.len())
        != Some(5 + usize::from(token.is_some()) + usize::from(target.is_some()))
        || before == after
        || !plain(before)
        || !plain(after)
    {
        return Err(invalid("expected only one plain text change"));
    }
    Ok(Request {
        token,
        project,
        entry,
        before,
        after,
        target,
    })
}

pub fn run(
    args: &Value,
    locate: impl Fn(&str, &str, Option<Range<usize>>) -> Result<Range<usize>, String>,
    remap: impl Fn(&Path, &Path) -> Result<SourceModel, String>,
) -> Reply {
    let Request {
        token,
        project,
        entry,
        before,
        after,
        target: target_arg,
    } = request(args)?;
    let target = file::Target::open(&project, entry).map_err(|e| invalid(&e.to_string()))?;
    let source = target.read().map_err(|e| invalid(&e.to_string()))?;
    let hash = digest(source.as_bytes());
    let selection = target_arg
        .map(|v| mapped_range(v, &hash))
        .transpose()
        .map_err(invalid)?;
    let range = locate(&source, before, selection).map_err(|e| invalid(&e))?;
    if source.get(range.clone()) != Some(before) {
        return Err(invalid("invalid literal range"));
    }
    if after.len() as u64 > file::LIMIT - (source.len() - range.len()) as u64 {
        return Err(invalid("replacement exceeds 2 MiB"));
    }
    let start = range.start;
    let mut next = source.clone();
    next.replace_range(range, after);
    locate(&next, after, Some(start..start + after.len())).map_err(|e| invalid(&e))?;
    let next_hash = digest(next.as_bytes());
    let key = json!([
        project
            .to_str()
            .ok_or_else(|| invalid("expected UTF-8 project path"))?,
        entry,
        target.identity(),
        target_arg.is_some(),
        hash,
        start,
        before,
        after,
        next_hash
    ]);
    let expected = digest(key.to_string().as_bytes());
    if token.is_some_and(|t| t != expected) {
        return Err(invalid("stale preview or changed request"));
    }

    let check = |hash: &str, text: &str| {
        verify(remap(&project, Path::new(entry))?, entry, hash, start, text)
    };
    let original = check(&hash, before).map_err(|e| invalid(&e))?;
    let mut result = json!({"status":"preview","written":false,"before":before,"after":after,
        "source":original,"nextSha256":next_hash,"token":expected});
    if token.is_none() {
        target
            .recheck(&source)
            .map_err(|e| invalid(&e.to_string()))?;
        return Ok(result);
    }

    let replacement = target
        .replace(&source, &next)
        .map_err(|e| invalid(&e.to_string()))?;
    result["written"] = json!(true);
    let verified = check(&next_hash, after).and_then(|evidence| {
        replacement.recheck(&next).map_err(|e| e.to_string())?;
        Ok(evidence)
    });
    match verified {
        Ok(evidence) => {
            result["status"] = json!("applied");
            result["remap"] = evidence;
            Ok(result)
        }
        Err(reason) => {
            result["status"] = json!("unverified");
            result["reason"] = json!(reason);
            Err((3, result))
        }
    }
}
