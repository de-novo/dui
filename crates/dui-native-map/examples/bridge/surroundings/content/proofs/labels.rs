//! Swift argument labels that affect a control's displayed output.
use super::*;
pub(super) fn silent(key: &str) -> bool {
    matches!(
        key,
        "action"
            | "actionHandler"
            | "selectedElementDidChangeHandler"
            | "role"
            | "comment"
            | "bundle"
            | "tableName"
            | "onEditingChanged"
            | "onCommit"
            | "onIncrement"
            | "onDecrement"
            | "handler"
            | "identifier"
            | "discoverabilityTitle"
            | "target"
            | "delegate"
            | "coder"
            | "id"
            | "store"
            | "userInfo"
            | "propertyList"
            | "alternates"
            | "input"
            | "modifierFlags"
            | "primaryAction"
            | "viewControllerProvider"
            | "payloadAction"
            | "onPaste"
            | "onDocumentOpen"
            | "payloadType"
            | "supportedContentTypes"
            | "contentType"
            | "value"
            | "tag"
            | "sources"
            | "prepareDocument"
            | "prepareDocumentURL"
            | "for"
            | "isPresented"
            | "onDismiss"
            | "activation"
            | "destination"
            | "columnCustomization"
            | "sortOrder"
            | "comparator"
            | "sortUsing"
            | "subject"
            | "frame"
            | "reuseIdentifier"
            | "nibName"
            | "compatibleWith"
            | "cellType"
            | "imageLiteralResourceName"
    )
}
pub(super) fn labels(input: Js) -> Js {
    let out = array();
    let name = string_value(input);
    if let Some((_, body)) = name.strip_suffix(')').and_then(|s| s.rsplit_once('('))
        && !body.contains(')')
    {
        let mut fields = body.split(':');
        fields.next_back();
        for k in fields {
            append(out, text(k))
        }
    }
    out
}
fn quiet(entry: Js, path: &str, label: Js) -> Result<bool, Js> {
    let platform = entry.field("platform");
    let widget = entry.field("widget");
    let segments = path.split('/').collect::<Vec<_>>();
    let follow = |n: usize| segments.iter().take(n).fold(widget, |v, key| v.field(key));
    let change = if path.is_empty() {
        widget
    } else {
        follow(segments.len())
    };
    let kind = change.field("type");
    let silent = silent(&string_value(label));
    if truth(kind) {
        let control = pair(port("bindingFor"), platform, kind)?.field("kind");
        let rule = callback(port("contentRule"), &[platform, kind, label, control])?.field("rule");
        return Ok(null(rule)
            || rule.yes("through")
            || if truth(rule) {
                !truth(pair(port("holds"), rule, change.field("arguments"))?)
            } else {
                silent
            });
    }
    let rules = single(port("changeRules"), platform)?;
    let owner = follow(segments.len().saturating_sub(2));
    let name = change.field("name");
    let said = if path.contains("modifiers/") {
        get(rules.field("modifiers"), name)
    } else {
        triple(port("callRule"), platform, owner.field("type"), name)?
    };
    Ok(silent
        || equal(label, text("animated"))
        || ["shown", "silent"]
            .iter()
            .any(|k| includes(fallback(said.field(k), array), label))
        || equal(said.field("at"), label)
        || equal(said.field("named"), label)
        || own(fallback(said.field("when"), fresh), label))
}
pub(super) fn prove(places: Js, input: Js) -> Outcome {
    let mut seen = std::collections::BTreeSet::new();
    for label in entries(labels(input)) {
        let word = string_value(label);
        if !seen.insert(word.clone()) {
            continue;
        }
        let mut first = NONE;
        let mut found = false;
        for row in entries(places) {
            let entry = at(row, 0);
            let path = string_value(at(row, 1));
            if quiet(entry, &path, label)? {
                continue;
            }
            let prefix = if path.is_empty() {
                path
            } else {
                format!("{path}/")
            };
            let value = effect::proof(entry, text(&format!("{prefix}arguments/{word}")))?;
            if first == NONE {
                first = value
            }
            found |= value.yes("where")
        }
        if first != NONE && !found {
            return Ok(reason(&format!(
                "{word}: {}",
                string_value(first.field("reason"))
            )));
        }
    }
    let mut first = NONE;
    let mut winner = NONE;
    for row in entries(places) {
        let value = effect::proof(at(row, 0), at(row, 1))?;
        if first == NONE {
            first = value
        }
        if winner == NONE && value.yes("where") {
            winner = value
        }
    }
    Ok(fallback(winner, || first))
}
