//! Flutter services/text_editing.dart, rendering/editable.dart and the
//! Material and Cupertino text_selection.dart controls (Flutter 3.50.4).
use super::{Change, F, Result, Scope, V, json, text};

pub(crate) fn position_offset(selection: &F) -> Option<&F> {
    let args = selection.at("arguments");
    let position = args.field("position").or_else(|| args.field("_"))?;
    if position.string("type")? != "dart:ui.TextPosition" {
        return None;
    }
    position.at("arguments").field("offset")
}

// A constructor and the SDK singleton built from it have the same handles.
// Do not accept arbitrary classes with a matching unqualified name.
fn standard_controls(value: &V) -> Option<&str> {
    if let Some(name) = value.as_str() {
        let (library, name) = name.split_once('.')?;
        return match (library, name) {
            (
                "material",
                "materialTextSelectionControls"
                | "materialTextSelectionHandleControls"
                | "desktopTextSelectionControls"
                | "desktopTextSelectionHandleControls",
            )
            | (
                "cupertino",
                "cupertinoTextSelectionControls"
                | "cupertinoTextSelectionHandleControls"
                | "cupertinoDesktopTextSelectionControls"
                | "cupertinoDesktopTextSelectionHandleControls",
            ) => Some(name),
            _ => None,
        };
    }
    if value
        .get("arguments")
        .is_some_and(|args| !args.as_object().is_some_and(|args| args.is_empty()))
    {
        return None;
    }
    match text(&value["type"]) {
        "material.MaterialTextSelectionHandleControls" => {
            Some("materialTextSelectionHandleControls")
        }
        "material.MaterialTextSelectionControls" => Some("materialTextSelectionControls"),
        "material.DesktopTextSelectionControls" => Some("desktopTextSelectionControls"),
        "cupertino.CupertinoTextSelectionHandleControls" => {
            Some("cupertinoTextSelectionHandleControls")
        }
        "cupertino.CupertinoTextSelectionControls" => Some("cupertinoTextSelectionControls"),
        "cupertino.CupertinoDesktopTextSelectionControls" => {
            Some("cupertinoDesktopTextSelectionControls")
        }
        _ => None,
    }
}

pub(super) fn controls(s: &Scope, c: &mut Change) -> Result<()> {
    for &i in &s.ids {
        let mut fact = s.facts[i].clone();
        if let Some(controls) = standard_controls(&fact["value"]) {
            fact["value"] = json!(controls);
        }
        c.gives.push(fact);
    }
    Ok(())
}

pub(super) fn notifier(s: &Scope, c: &mut Change) -> Result<()> {
    for &i in &s.ids {
        let mut fact = s.facts[i].clone();
        let v = &fact["value"];
        if v["type"] == "foundation.ValueNotifier" {
            let args = &v["arguments"];
            let show = args
                .get("value")
                .or_else(|| args.get("_"))
                .and_then(V::as_bool)
                .ok_or("The cursor notifier needs a resolved boolean value")?;
            fact["value"] = json!(show);
        }
        c.gives.push(fact);
    }
    Ok(())
}
