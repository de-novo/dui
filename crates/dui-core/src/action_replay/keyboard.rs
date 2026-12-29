//! Synthetic activation and traversal, without arbitrary keystroke recording.
use super::{ActionKind, label, present};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stroke {
    pub key: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ctrl: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub alt: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shift: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub meta: bool,
}

impl Stroke {
    pub(super) fn valid(kind: ActionKind, stroke: Option<&Self>) -> bool {
        if kind != ActionKind::Key {
            return stroke.is_none();
        }
        let Some(stroke) = stroke else {
            return false;
        };
        if stroke.ctrl || stroke.alt || stroke.meta {
            return matches!(stroke.key.as_bytes(), [b'a'..=b'z']);
        }
        stroke.key == "Tab" || !stroke.shift && matches!(stroke.key.as_str(), "Enter" | "Space")
    }

    pub fn name(&self) -> String {
        let mut name = String::new();
        for (set, key) in [
            (self.ctrl, "Ctrl+"),
            (self.alt, "Alt+"),
            (self.shift, "Shift+"),
            (self.meta, "Meta+"),
        ] {
            if set {
                name.push_str(key);
            }
        }
        name.push_str(&self.key);
        name
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KeyEventKind {
    KeyDown,
    KeyPress,
    KeyUp,
    Focus,
    Blur,
    Click,
    Input,
    Change,
    Invalid,
    Submit,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KeyEvent {
    pub kind: KeyEventKind,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub target_id: Option<String>,
    pub prevented: bool,
    /// The host suppressed an otherwise uncancelled form navigation.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub submission_blocked: bool,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub submitter_id: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum KeyDefault {
    Cancelled,
    Focus,
    Activate,
    Submit,
    None,
    Unsupported,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KeyboardEvidence {
    pub trusted: bool,
    pub focus_before: String,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub focus_after: Option<String>,
    pub default_action: KeyDefault,
    pub events: Vec<KeyEvent>,
}

impl KeyboardEvidence {
    pub(super) fn valid(&self, target: &str) -> bool {
        !self.trusted
            && self.focus_before == target
            && self.focus_after.as_deref().is_none_or(label)
            && self.events.len() <= 64
            && self.events.first().is_some_and(|event| {
                event.kind == KeyEventKind::KeyDown && event.target_id.as_deref() == Some(target)
            })
            && self
                .events
                .iter()
                .any(|event| event.kind == KeyEventKind::KeyUp)
            && self.events.iter().all(|event| {
                event.target_id.as_deref().is_none_or(label)
                    && (!event.submission_blocked
                        || event.kind == KeyEventKind::Submit && !event.prevented)
                    && event
                        .submitter_id
                        .as_deref()
                        .is_none_or(|id| event.kind == KeyEventKind::Submit && label(id))
            })
            && (self.default_action != KeyDefault::Cancelled
                || self.events.iter().any(|event| event.prevented))
    }
}
