//! Project JSX observations into controls and overlay edit locations. The
//! compiler supplies the actual type, symbol and declaration for each site.
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub(super) const LITERALS: &[&str] = &[
    "StringLiteral",
    "NoSubstitutionTemplateLiteral",
    "NumericLiteral",
    "TrueKeyword",
    "FalseKeyword",
    "NullKeyword",
];
const RULE: &[&str] = &[
    "open",
    "defaultOpen",
    "visible",
    "value",
    "defaultValue",
    "checked",
    "defaultChecked",
];
const COMPONENT: &[&str] = &[
    "open",
    "defaultOpen",
    "isOpen",
    "visible",
    "checked",
    "defaultChecked",
    "selected",
    "disabled",
    "loading",
    "expanded",
    "value",
    "defaultValue",
    "status",
    "variant",
    "size",
    "mode",
    "activeTab",
    "state",
];
const ARIA: &[&str] = &[
    "aria-expanded",
    "aria-selected",
    "aria-checked",
    "aria-pressed",
    "aria-disabled",
    "aria-hidden",
    "aria-invalid",
    "aria-current",
    "aria-busy",
    "data-state",
];

pub(super) fn attributes() -> BTreeSet<&'static str> {
    RULE.iter()
        .chain(COMPONENT)
        .chain(ARIA)
        .copied()
        .chain(["role"])
        .collect()
}

fn html(tag: &str, name: &str) -> bool {
    match name {
        "open" => matches!(tag, "dialog" | "details"),
        "checked" | "defaultChecked" => tag == "input",
        "disabled" => matches!(tag, "input" | "select" | "textarea" | "button" | "fieldset"),
        "value" | "defaultValue" => matches!(tag, "input" | "select" | "textarea"),
        _ => false,
    }
}

fn default_field(package: &str) -> Value {
    let (name, kind) = if ["tabs", "select", "accordion"]
        .iter()
        .any(|part| package.contains(part))
    {
        ("value", "string")
    } else if package.contains("switch") || package.contains("checkbox") {
        ("checked", "boolean")
    } else {
        ("open", "boolean")
    };
    json!({"name":name,"type":kind,"shape":{"kind":kind}})
}

fn fields(attrs: &[Value], tag: &str, component: bool, ruled: bool) -> Vec<Value> {
    let mut seen = BTreeSet::new();
    let mut fields = Vec::new();
    for attr in attrs {
        let Some(name) = attr["name"].as_str() else {
            continue;
        };
        if ruled {
            if !RULE.contains(&name) {
                continue;
            }
        } else {
            let allowed = ARIA.contains(&name)
                || if component {
                    COMPONENT.contains(&name)
                } else {
                    html(tag, name)
                };
            if !allowed
                || attr["expr"].is_null()
                || attr["syntax"]
                    .as_str()
                    .is_some_and(|s| LITERALS.contains(&s))
            {
                continue;
            }
        }
        if !seen.insert(name) {
            continue;
        }
        let fallback = if ruled { "boolean" } else { "unknown" };
        let mut field = json!({"name":name,"type":attr["type"].as_str().unwrap_or(fallback)});
        field["shape"] = attr
            .get("shape")
            .cloned()
            .unwrap_or_else(|| json!({"kind":fallback}));
        fields.push(field);
    }
    fields
}

pub(super) fn expand(mut row: Value, rules: &[Value], output: &mut Vec<Value>) {
    if row["kind"] != "jsxObservation" {
        output.push(row);
        return;
    }
    let site = row
        .as_object_mut()
        .expect("JSX row")
        .remove("site")
        .unwrap_or_default();
    let tag = site["tag"].as_str().unwrap_or_default();
    let path = site["declaration"].as_str().unwrap_or_default();
    let rule = rules.iter().find(|rule| {
        let package = rule["package"].as_str().unwrap_or_default();
        rule["symbol"] == site["symbol"]
            && (path.contains(&format!("/node_modules/{package}/"))
                || path.contains(&format!("/node_modules/@types/{package}/")))
    });
    if tag.is_empty() && rule.is_none() {
        return;
    }
    let attrs = site["attributes"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let component = tag.as_bytes().first().is_some_and(u8::is_ascii_uppercase);
    let lower = tag.to_lowercase();
    let mut fields = fields(attrs, &lower, component, rule.is_some());
    let (package, overlay) = if let Some(rule) = rule {
        let package = rule["package"].as_str().unwrap_or_default();
        if fields.is_empty() {
            fields.push(default_field(package));
        }
        let overlay = if (package.contains("dialog") || package.contains("popover"))
            && matches!(
                rule["symbol"].as_str(),
                Some("Root" | "Dialog" | "AlertDialog" | "Popover")
            ) {
            Some(("open", true))
        } else if package == "react-native" && rule["symbol"] == "Modal" {
            Some(("visible", false))
        } else {
            None
        };
        (package, overlay)
    } else {
        if fields.is_empty() {
            return;
        }
        let overlay = if component || lower == "dialog" {
            fields
                .iter()
                .find_map(|field| match field["name"].as_str() {
                    Some("open") => Some(("open", false)),
                    Some("isOpen") if component => Some(("isOpen", false)),
                    _ => None,
                })
        } else {
            None
        };
        (if component { "react" } else { "html-aria" }, overlay)
    };
    row["label"] = if tag.is_empty() {
        site["symbol"].clone()
    } else {
        tag.into()
    };
    row["package"] = package.into();
    let mut control = row.clone();
    control["kind"] = "control".into();
    if let Some(role) = attrs
        .iter()
        .rev()
        .filter(|a| a["name"] == "role")
        .find_map(|a| a["literal"].as_str())
        .filter(|role| !role.is_empty())
    {
        control["ariaRole"] = role.into();
    }
    control["fields"] = Value::Array(fields);
    output.push(control);
    let Some((prop, insert)) = overlay else {
        return;
    };
    if site["tagEnd"].is_null() {
        return;
    }
    if let Some(attr) = attrs.iter().find(|a| a["name"] == prop) {
        if attr["expr"].is_null() {
            return;
        }
        row["expr"] = attr["expr"].clone();
    } else if insert {
        row["insertAt"] = site["tagEnd"].clone();
    } else {
        return;
    }
    row["kind"] = "overlay".into();
    row["label"] = tag.into();
    row["prop"] = prop.into();
    output.push(row);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn project(tag: &str, attrs: Value) -> Vec<Value> {
        let mut output = Vec::new();
        let row = json!({"kind":"jsxObservation","site":{"tag":tag,"symbol":"Root","tagEnd":42,"declaration":"/node_modules/@types/dialog/index.d.ts","attributes":attrs}});
        let rules = if tag == "Dialog.Root" {
            vec![json!({"package":"dialog","symbol":"Root"})]
        } else {
            vec![]
        };
        expand(row, &rules, &mut output);
        output
    }
    #[test]
    fn rule_defaults_do_not_overwrite_explicit_open() {
        let rows = project("Dialog.Root", json!([]));
        assert_eq!(rows[0]["fields"][0]["name"], "open");
        assert_eq!(rows[1]["insertAt"], 42);
        assert_eq!(project("Dialog.Root", json!([{"name":"open"}])).len(), 1);
        assert_eq!(default_field("tabs")["type"], "string");
        assert_eq!(default_field("checkbox")["name"], "checked");
    }
    #[test]
    fn dynamic_attributes_keep_first_expression_and_last_literal_role() {
        let attrs = json!([{"name":"role","literal":"a"},{"name":"role","literal":"b"},
            {"name":"open","expr":[2,3],"syntax":"Identifier","type":"boolean","shape":{"kind":"boolean"}},
            {"name":"open","expr":[4,5]},{"name":"aria-busy","expr":[6,7],"syntax":"TrueKeyword"}]);
        let rows = project("dialog", attrs.clone());
        assert_eq!(rows[0]["ariaRole"], "b");
        assert_eq!(rows[0]["fields"].as_array().expect("fields").len(), 1);
        assert_eq!(rows[1]["expr"], json!([2, 3]));
        assert_eq!(project("details", attrs.clone()).len(), 1);
        assert!(project("div", attrs).is_empty());
    }
}
