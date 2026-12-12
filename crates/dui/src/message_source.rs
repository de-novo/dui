use crate::{Reply, failure};
use serde_json::json;
use std::{ffi::OsString, fs, path::Path};

pub fn command(args: &[OsString]) -> Reply {
    let usage = "expected message-source PROJECT MODEL NODE --locale LOCALE [--preview TEXT]";
    let [project, model, node, options @ ..] = args else {
        return Err(failure(2, usage));
    };
    let (locale, preview) = match options {
        [] => (None, None),
        [option, _] if option == "--preview" => (None, None),
        [flag, locale] if flag == "--locale" => (locale.to_str(), None),
        [flag, locale, option, text] if flag == "--locale" && option == "--preview" => (
            locale.to_str(),
            Some(text.to_str().ok_or_else(|| failure(2, usage))?),
        ),
        _ => return Err(failure(2, usage)),
    };
    let bytes = fs::read(model).map_err(|e| failure(2, &e.to_string()))?;
    let model = serde_json::from_slice(&bytes).map_err(|_| failure(2, "invalid source model"))?;
    let result = dui_lang_typescript::trace_message_source(
        Path::new(project),
        &model,
        node.to_str().ok_or_else(|| failure(2, usage))?,
        locale.unwrap_or_default(),
        preview,
    );
    Ok(result.unwrap_or_else(|reason| {
        json!({
            "status":"unresolved", "reason":reason, "application":"blocked"
        })
    }))
}
