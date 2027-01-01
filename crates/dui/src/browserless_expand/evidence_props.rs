//! Owns the reserved model props that carry executed control, scroll, popover and image evidence.

use serde_json::{Map, Value, json};

pub(super) fn literal(value: Value) -> Value {
    json!({"kind":"literal","value":value})
}

/// Explicit asset binding forbids retrying a missing image from the project source tree.
pub(crate) const EXECUTED_ASSET_PREFIX_PROP: &str = "data-dui-asset-prefix";
/// The same-origin path the executor loaded an image from (see `ExecutedDocument`).
pub(crate) const EXECUTED_IMAGE_PATH_PROP: &str = "data-dui-image-path";
/// The address of another origin the executor loaded an image from, the one it chose of a
/// `srcset`. Its bytes are those `ExecutedDocument::remote_resources` records for it.
pub(crate) const EXECUTED_IMAGE_URL_PROP: &str = "data-dui-image-url";
/// The digest of the bytes that a running server answered for an image. They are kept beside
/// those of other origins, because the file that the address names can be another one or none.
pub(crate) const EXECUTED_IMAGE_DIGEST_PROP: &str = "data-dui-image-sha256";

pub(super) fn execution_image_evidence(
    execution: &Value,
) -> std::collections::BTreeMap<String, Value> {
    execution
        .get("images")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|image| Some((image.get("xpath")?.as_str()?.to_owned(), image.clone())))
        .collect()
}

pub(super) fn execution_canvas_evidence(
    execution: &Value,
) -> std::collections::BTreeMap<String, Value> {
    execution
        .get("canvases")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|canvas| Some((canvas.get("xpath")?.as_str()?.to_owned(), canvas.clone())))
        .collect()
}

/// Observed form-control IDL state from the settled DOM, keyed by the executor's field name.
/// Each field becomes `data-dui-control-<name>` with its value and
/// `data-dui-control-<name>-source` with `markup` or `property`.
const CONTROL_STATE_PROPS: [(&str, &str); 5] = [
    ("value", "data-dui-control-value"),
    ("checked", "data-dui-control-checked"),
    ("indeterminate", "data-dui-control-indeterminate"),
    ("selected", "data-dui-control-selected"),
    ("selectedIndex", "data-dui-control-selected-index"),
];

pub(super) const POPOVER_OPEN_PROP: &str = "data-dui-popover-open";
/// Marks the dialog that execution saw `showModal()` open, which `:modal` matches.
pub(super) const DIALOG_MODAL_PROP: &str = "data-dui-dialog-modal";

/// The top-layer state props only execution may write.
pub(super) fn reserved_popover_prop(name: &str) -> bool {
    name.eq_ignore_ascii_case(POPOVER_OPEN_PROP) || name.eq_ignore_ascii_case(DIALOG_MODAL_PROP)
}

/// Settled popover visibility from the browserless executor. Only a boolean
/// worker observation is an open/closed answer. An executed element carrying
/// `popover` without that observation is unknown rather than silently closed;
/// markup attributes cannot spoof any of these reserved values.
pub(super) fn insert_popover_state_props(
    props: &mut Map<String, Value>,
    popover: Option<&Value>,
    has_popover_attribute: bool,
) {
    let observed = popover
        .and_then(Value::as_object)
        .and_then(|popover| popover.get("open"))
        .and_then(Value::as_bool);
    let value = match observed {
        Some(open) => open.to_string(),
        None if has_popover_attribute => "unknown".to_owned(),
        None => return,
    };
    props.insert(POPOVER_OPEN_PROP.into(), literal(Value::String(value)));
}

pub(super) fn insert_control_state_props(
    props: &mut Map<String, Value>,
    control: &Map<String, Value>,
) {
    for (field, prop) in CONTROL_STATE_PROPS {
        let Some(entry) = control.get(field).and_then(Value::as_object) else {
            continue;
        };
        let Some(source) = entry
            .get("source")
            .and_then(Value::as_str)
            .filter(|source| matches!(*source, "markup" | "property"))
        else {
            continue;
        };
        let value = match entry.get("value") {
            Some(Value::String(text)) => text.clone(),
            Some(Value::Bool(flag)) => flag.to_string(),
            Some(Value::Number(number)) => number.to_string(),
            _ => continue,
        };
        props.insert(prop.into(), literal(Value::String(value)));
        props.insert(
            format!("{prop}-source"),
            literal(Value::String(source.to_owned())),
        );
    }
}

// Only worker observations may populate these literal props. HTML attribute
// names are case-insensitive, including when static evidence is reattached.
pub(super) const SCROLL_STATE_PROPS: [(&str, &str); 4] = [
    ("left", "data-dui-scroll-left"),
    ("top", "data-dui-scroll-top"),
    ("maxLeft", "data-dui-scroll-max-left"),
    ("maxTop", "data-dui-scroll-max-top"),
];

pub(super) fn reserved_scroll_prop(name: &str) -> bool {
    SCROLL_STATE_PROPS
        .iter()
        .any(|(_, prop)| name.eq_ignore_ascii_case(prop))
}

pub(super) fn insert_scroll_state_props(
    props: &mut Map<String, Value>,
    scroll: &Map<String, Value>,
) {
    let [Some(left), Some(top), Some(max_left), Some(max_top)] =
        SCROLL_STATE_PROPS.map(|(field, _)| {
            scroll
                .get(field)
                .and_then(Value::as_f64)
                .filter(|n| n.is_finite() && *n >= 0.0)
        })
    else {
        return;
    };
    if left > max_left || top > max_top || (left == 0.0 && top == 0.0) {
        return;
    }
    for ((_, prop), value) in SCROLL_STATE_PROPS
        .into_iter()
        .zip([left, top, max_left, max_top])
    {
        props.insert(prop.into(), literal(Value::String(value.to_string())));
    }
}
pub(super) const RUNTIME_INLINE_STYLE_PROP: &str = "data-dui-execution-inline-style";
