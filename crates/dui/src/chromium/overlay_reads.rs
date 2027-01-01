//! Decides which controls may be pressed to find an overlay, what an open overlay is called and
//! whether it only enlarges a picture. The page only reads the DOM.

use super::{
    page_reads::{cut, is_space, one_line, rounded, rows, text},
    render_tree::render_tree,
};
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

const MAX_TRIGGERS: usize = 12;
const MAX_LABEL: usize = 60;
const MAX_TITLE: usize = 80;
const MAX_SLUG: usize = 40;
/// A smaller control is hidden from a pointer, or only for screen readers.
const MIN_SIDE: f64 = 16.;

/// Labels of controls that leave the screen, change data or only close something.
static UNSAFE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?-u:\b)(logout|log out|sign out|delete|remove|reset|destroy|clear|cancel|close|submit|save|back|next|prev|previous|download|export)(?-u:\b)|로그아웃|삭제|제거|초기화|취소|닫기|저장|탈퇴|다운로드|내보내기|退出|删除|移除|重置|取消|关闭|保存|下载|导出|ログアウト|削除|リセット|キャンセル|閉じる|保存",
    )
    .expect("fixed pattern")
});

/// Names of the buttons that a picture viewer needs.
static VIEWER_BUTTON: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:(?:close|dismiss|next|prev(?:ious)?)(?: (?:image(?: preview)?|preview|dialog))?|[×✕x])$",
    )
    .expect("fixed pattern")
});

/// A control that may open an overlay.
#[derive(Debug, PartialEq)]
pub(super) struct Trigger {
    /// Its place in the reading.
    pub(super) index: usize,
    /// Its place among the triggers of the screen.
    pub(super) place: usize,
    pub(super) label: String,
    pub(super) is_in_header: bool,
    /// Position and size. With the label it names a control that several screens share.
    pub(super) rect: [i64; 4],
}

impl Trigger {
    pub(super) fn scope(&self) -> &'static str {
        if self.is_in_header { "header" } else { "main" }
    }
}

fn trigger(index: usize, control: &Value) -> Option<Trigger> {
    let role = text(control, "role").to_lowercase();
    let popup = text(control, "popup").to_lowercase();
    // The markup itself says that the control opens a dialog or a popover.
    let is_declared = control["declared"] == true;
    let rect = &control["rect"];
    let side = |key: &str| rect[key].as_f64().unwrap_or_default();
    let refused = ["disabled", "inForm", "inNavigation", "submits"]
        .iter()
        .any(|key| control[*key] == true)
        || matches!(
            role.as_str(),
            "tab"
                | "checkbox"
                | "radio"
                | "switch"
                | "combobox"
                | "menuitem"
                | "option"
                | "treeitem"
        )
        || (!is_declared && matches!(popup.as_str(), "menu" | "listbox"))
        || side("width") < MIN_SIDE
        || side("height") < MIN_SIDE
        || text(control, "display") == "none"
        || text(control, "visibility") == "hidden"
        || text(control, "opacity") == "0";
    if refused {
        return None;
    }
    let label = ["ariaLabel", "title", "text"]
        .map(|key| text(control, key))
        .into_iter()
        .find(|label| !label.is_empty())
        .unwrap_or_default();
    let mut label = one_line(label, MAX_LABEL);
    let is_nameless = label.bytes().all(|byte| byte.is_ascii_digit());
    if UNSAFE.is_match(&label) || (!is_declared && is_nameless) {
        return None;
    }
    if label.is_empty() {
        "Dialog".clone_into(&mut label);
    }
    Some(Trigger {
        index,
        place: 0,
        label,
        is_in_header: control["inHeader"] == true,
        rect: ["x", "y", "width", "height"].map(|key| rounded(&rect[key])),
    })
}

/// The controls that are safe to press, those that declare their overlay first.
pub(super) fn triggers(reading: &Value) -> Option<Vec<Trigger>> {
    let mut found: Vec<_> = reading
        .as_array()?
        .iter()
        .enumerate()
        .filter_map(|(index, control)| {
            Some((control["declared"] != true, trigger(index, control)?))
        })
        .collect();
    found.sort_by_key(|(is_guess, _)| *is_guess);
    Some(
        found
            .into_iter()
            .take(MAX_TRIGGERS)
            .enumerate()
            .map(|(place, (_, trigger))| Trigger { place, ..trigger })
            .collect(),
    )
}

/// Title and slug of an open dialog: its label, its first heading, or `fallback`. The slug is
/// empty when the title has no letter or digit that an address can use.
pub(super) fn dialog_name(reading: &Value, fallback: &str) -> (String, String) {
    let trimmed = |text: &str| text.trim_matches(is_space).to_owned();
    let references = || {
        let texts: Vec<_> = rows(reading, "labelledBy")
            .iter()
            .filter_map(Value::as_str)
            .map(trimmed)
            .filter(|text| !text.is_empty())
            .collect();
        texts.join(" ")
    };
    let title = Some(trimmed(text(reading, "ariaLabel")))
        .filter(|title| !title.is_empty())
        .or_else(|| Some(references()).filter(|title| !title.is_empty()))
        .or_else(|| {
            Some(one_line(text(reading, "heading"), usize::MAX)).filter(|title| !title.is_empty())
        })
        .unwrap_or_else(|| fallback.to_owned());
    let title = cut(&title, MAX_TITLE);
    let lower = title.to_lowercase();
    let words: Vec<_> = lower
        .split(|c: char| !matches!(c, 'a'..='z' | '0'..='9'))
        .filter(|word| !word.is_empty())
        .collect();
    let slug = words.join("-").chars().take(MAX_SLUG).collect();
    (title, slug)
}

/// Whether a dialog only shows a picture and the buttons of its viewer.
pub(super) fn is_image_preview(reading: &Value) -> bool {
    reading["hasImage"] == true
        && reading["hasInput"] == false
        && text(reading, "rest").chars().all(is_space)
        && rows(reading, "controls").iter().all(|control| {
            if control["isButton"] == true {
                let name = text(control, "name").trim_matches(is_space);
                VIEWER_BUTTON.is_match(&name.to_ascii_lowercase())
            } else {
                control["isDecoration"] == true
            }
        })
}

/// The dialog that a compiler fact opened. `null` when none is open.
pub(super) fn forced_dialog(reading: &Value) -> Value {
    if !reading.is_object() {
        return Value::Null;
    }
    let (title, slug) = dialog_name(&reading["name"], "Dialog");
    json!({
        "title": title,
        "slug": if slug.is_empty() { "dialog".to_owned() } else { slug },
        "renderTree": render_tree(reading),
    })
}

#[cfg(test)]
#[path = "overlay_reads/tests.rs"]
mod tests;
