use crate::Reply;
use serde_json::Value;

#[cfg(unix)]
pub fn command(args: &Value) -> Reply {
    use dui_built_css::remote;
    // Even a syntax map can discover remote stylesheets. Do not populate caches
    // during preview or verification, and restore the setting for the next MCP call.
    let offline = remote::offline();
    remote::set_offline(true);
    let result =
        dui_app::source_edit::run(args, dui_lang_typescript::jsx_text_range, |root, entry| {
            dui_lang_typescript::extract_with_css(root, entry, None)
        });
    remote::set_offline(offline);
    result
}

#[cfg(not(unix))]
pub fn command(_: &Value) -> Reply {
    Err(crate::failure(2, "source edits require Unix file guards"))
}
