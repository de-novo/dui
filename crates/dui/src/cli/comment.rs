//! Owns the `comment` command.

use super::options::Failure;
use crate::{
    comments,
    ports::{Reply, failure},
};
use serde_json::{Value, json};
use std::ffi::{OsStr, OsString};

pub(super) fn comment_command(tail: &[OsString]) -> Reply {
    let (command, argument) = match tail {
        [command] => (command.to_str(), None),
        [command, argument] => (command.to_str(), Some(argument)),
        _ => (None, None),
    };
    match (command, argument) {
        (Some("add"), Some(comment)) => comments::add(&parse_json(comment, "comment")?),
        (Some("list"), None) => comments::list(&json!({})),
        (Some("list"), Some(filter)) => comments::list(&parse_json(filter, "filter")?),
        (Some("resolve"), Some(id)) => comments::resolve(&comment_id(id)?),
        (Some("reopen"), Some(id)) => comments::reopen(&comment_id(id)?),
        _ => Err(failure(
            2,
            "expected comment <add JSON | list [JSON] | resolve ID | reopen ID>",
        )),
    }
}

fn parse_json(raw: &OsStr, name: &str) -> Result<Value, Failure> {
    let text = raw
        .to_str()
        .ok_or_else(|| failure(2, &format!("invalid UTF-8 {name} JSON")))?;
    serde_json::from_str(text).map_err(|e| failure(2, &format!("invalid {name} JSON: {e}")))
}

fn comment_id(raw: &OsStr) -> Result<Value, Failure> {
    let id = raw
        .to_str()
        .ok_or_else(|| failure(2, "invalid comment id"))?;
    Ok(json!({ "id": id }))
}
