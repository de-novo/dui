use crate::diff::{RenderNodeSnapshot, RenderRect};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AndroidDevice {
    pub serial: String,
    pub state: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AndroidManifestActivity {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub component: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class_name: Option<String>,
    pub source: String,
    pub line: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exported: Option<bool>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub launcher: bool,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AndroidManifestParseResult {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    pub activities: Vec<AndroidManifestActivity>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub limitations: Vec<String>,
}

fn is_static_android_identifier(value: &str) -> bool {
    !value.is_empty()
        && !value.contains("${")
        && !value.starts_with('@')
        && !value.bytes().any(|b| b.is_ascii_whitespace())
}

fn is_static_android_package(value: &str) -> bool {
    is_static_android_identifier(value)
        && value.contains('.')
        && value.split('.').all(|segment| {
            !segment.is_empty()
                && segment
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        })
}

fn resolve_android_component(
    package: Option<&str>,
    activity_name: &str,
) -> (Option<String>, Option<String>) {
    let pkg = package.filter(|p| is_static_android_package(p));
    if activity_name.starts_with('.') {
        match pkg {
            Some(p) => (
                Some(format!("{p}/{activity_name}")),
                Some(format!("{p}{activity_name}")),
            ),
            None => (None, None),
        }
    } else if !activity_name.contains('.') {
        match pkg {
            Some(p) => (
                Some(format!("{p}/.{activity_name}")),
                Some(format!("{p}.{activity_name}")),
            ),
            None => (None, None),
        }
    } else {
        let component = pkg.map(|p| {
            match activity_name
                .strip_prefix(p)
                .filter(|suffix| suffix.starts_with('.'))
            {
                Some(suffix) => format!("{p}/{suffix}"),
                None => format!("{p}/{activity_name}"),
            }
        });
        (component, Some(activity_name.to_owned()))
    }
}

fn find_xml_tag_end(xml: &str, start: usize) -> Option<usize> {
    let bytes = xml.as_bytes();
    let mut i = start;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None if b == b'"' || b == b'\'' => quote = Some(b),
            None if b == b'>' => return Some(i),
            None => {}
        }
        i += 1;
    }
    None
}

pub fn parse_android_manifest(
    xml: &str,
    manifest_path: &str,
    fallback_package: Option<&str>,
) -> AndroidManifestParseResult {
    let fallback = fallback_package.filter(|p| is_static_android_package(p));
    let mut manifest_package: Option<String> = None;
    let mut activities = Vec::new();
    let mut limitations = Vec::new();
    let mut current_activity: Option<usize> = None;
    let mut in_intent_filter = false;
    let mut has_main_action = false;
    let mut has_launcher_category = false;

    let mut pos = 0;
    while let Some(rel_lt) = xml[pos..].find('<') {
        let lt = pos + rel_lt;
        if xml[lt..].starts_with("<!--") {
            let Some(end) = xml[lt + 4..].find("-->") else {
                break;
            };
            pos = lt + 4 + end + 3;
            continue;
        }
        if xml[lt..].starts_with("<![CDATA[") {
            let Some(end) = xml[lt + 9..].find("]]>") else {
                break;
            };
            pos = lt + 9 + end + 3;
            continue;
        }
        let Some(gt) = find_xml_tag_end(xml, lt + 1) else {
            break;
        };
        let token = xml[lt + 1..gt].trim();
        pos = gt + 1;

        if token.is_empty() || token.starts_with('?') || token.starts_with('!') {
            continue;
        }
        let tag_end = if let Some(stripped) = token.strip_prefix('/') {
            stripped
                .find(|c: char| c.is_ascii_whitespace() || c == '/')
                .map_or(token.len(), |i| i + 1)
        } else {
            token
                .find(|c: char| c.is_ascii_whitespace() || c == '/')
                .unwrap_or(token.len())
        };
        let tag = &token[..tag_end];
        let rest = &token[tag_end..];
        let self_closing = rest.trim_end().ends_with('/');
        let attr_str = rest.trim_end().trim_end_matches('/');

        match tag {
            "manifest" => {
                let attrs = parse_xml_attributes(attr_str);
                if let Some(pkg) = attrs
                    .get("package")
                    .map(|v| v.trim())
                    .filter(|p| is_static_android_package(p))
                {
                    manifest_package = Some(pkg.to_owned());
                }
            }
            "activity" => {
                let line = 1 + xml[..lt].bytes().filter(|&b| b == b'\n').count() as u32;
                let attrs = parse_xml_attributes(attr_str);
                in_intent_filter = false;
                has_main_action = false;
                has_launcher_category = false;
                let name = attrs
                    .get("android:name")
                    .map(|v| v.trim())
                    .unwrap_or_default();
                if attrs.get("android:enabled").map(String::as_str) == Some("false") {
                    let label = if name.is_empty() { "<unnamed>" } else { name };
                    limitations.push(format!(
                        "{manifest_path}:{line}: activity `{label}` is disabled (android:enabled=\"false\")"
                    ));
                    current_activity = None;
                    continue;
                }
                if !is_static_android_identifier(name) {
                    limitations.push(format!(
                        "{manifest_path}:{line}: activity declaration has missing or dynamic android:name"
                    ));
                    current_activity = None;
                    continue;
                }
                let effective_pkg = manifest_package.as_deref().or(fallback);
                let (component, class_name) = resolve_android_component(effective_pkg, name);
                let exported = attrs
                    .get("android:exported")
                    .and_then(|v| match v.as_str() {
                        "true" => Some(true),
                        "false" => Some(false),
                        _ => None,
                    });
                activities.push(AndroidManifestActivity {
                    name: name.to_owned(),
                    component,
                    class_name,
                    source: manifest_path.to_owned(),
                    line,
                    exported,
                    launcher: false,
                });
                current_activity = (!self_closing).then_some(activities.len() - 1);
            }
            "/activity" => {
                current_activity = None;
                in_intent_filter = false;
                has_main_action = false;
                has_launcher_category = false;
            }
            "intent-filter" if current_activity.is_some() && !self_closing => {
                in_intent_filter = true;
                has_main_action = false;
                has_launcher_category = false;
            }
            "/intent-filter" => {
                if in_intent_filter
                    && has_main_action
                    && has_launcher_category
                    && let Some(idx) = current_activity
                {
                    activities[idx].launcher = true;
                }
                in_intent_filter = false;
                has_main_action = false;
                has_launcher_category = false;
            }
            "action" if in_intent_filter => {
                let attrs = parse_xml_attributes(attr_str);
                if attrs.get("android:name").map(String::as_str)
                    == Some("android.intent.action.MAIN")
                {
                    has_main_action = true;
                }
            }
            "category" if in_intent_filter => {
                let attrs = parse_xml_attributes(attr_str);
                if attrs.get("android:name").map(String::as_str)
                    == Some("android.intent.category.LAUNCHER")
                {
                    has_launcher_category = true;
                }
            }
            _ => {}
        }
    }

    AndroidManifestParseResult {
        package: manifest_package.or_else(|| fallback.map(str::to_owned)),
        activities,
        limitations,
    }
}

fn strip_gradle_comments(gradle: &str) -> String {
    let bytes = gradle.as_bytes();
    let mut out = String::with_capacity(gradle.len());
    let mut i = 0;
    let mut quote: Option<u8> = None;
    let mut chunk_start = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if b == b'"' || b == b'\'' {
            quote = Some(b);
            i += 1;
        } else if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
            out.push_str(&gradle[chunk_start..i]);
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            chunk_start = i;
        } else if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
            out.push_str(&gradle[chunk_start..i]);
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                if bytes[i] == b'\n' {
                    out.push('\n');
                }
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            chunk_start = i;
        } else {
            i += 1;
        }
    }
    out.push_str(&gradle[chunk_start..]);
    out
}

fn extract_gradle_quoted_value(line: &str, key: &str) -> Option<String> {
    let mut search_from = 0;
    while let Some(rel) = line[search_from..].find(key) {
        let start = search_from + rel;
        search_from = start + key.len();
        let prev_ok = start == 0
            || !line.as_bytes()[start - 1].is_ascii_alphanumeric()
                && !matches!(line.as_bytes()[start - 1], b'_' | b'.');
        if !prev_ok {
            continue;
        }
        let rest = &line[start + key.len()..];
        if !rest.starts_with(|c: char| c.is_ascii_whitespace() || c == '=') {
            continue;
        }
        let rest = rest.trim_start();
        let rest = rest.strip_prefix('=').map_or(rest, str::trim_start);
        let Some(quote) = rest.as_bytes().first().copied() else {
            continue;
        };
        if quote != b'"' && quote != b'\'' {
            continue;
        }
        let inner = &rest[1..];
        let Some(end) = inner.find(quote as char) else {
            continue;
        };
        let value = inner[..end].trim();
        if is_static_android_package(value) {
            return Some(value.to_owned());
        }
    }
    None
}

pub fn parse_gradle_android_package(gradle: &str) -> Option<String> {
    let cleaned = strip_gradle_comments(gradle);
    let mut application_id = None;
    let mut namespace = None;
    for line in cleaned.lines() {
        if application_id.is_none()
            && let Some(val) = extract_gradle_quoted_value(line, "applicationId")
        {
            application_id = Some(val);
        }
        if namespace.is_none()
            && let Some(val) = extract_gradle_quoted_value(line, "namespace")
        {
            namespace = Some(val);
        }
    }
    application_id.or(namespace)
}

pub fn android_activity_matches(activity: &AndroidManifestActivity, configured: &str) -> bool {
    let configured = configured.trim();
    if configured.is_empty() {
        return false;
    }
    if activity.component.as_deref() == Some(configured)
        || activity.class_name.as_deref() == Some(configured)
        || activity.name == configured
    {
        return true;
    }
    if let Some((pkg, raw_cls)) = configured.split_once('/') {
        let full = if raw_cls.starts_with('.') {
            format!("{pkg}{raw_cls}")
        } else if !raw_cls.contains('.') {
            format!("{pkg}.{raw_cls}")
        } else {
            raw_cls.to_owned()
        };
        if activity.class_name.as_deref() == Some(full.as_str()) {
            return true;
        }
        if let Some(short) = full.strip_prefix(pkg).filter(|s| s.starts_with('.'))
            && activity.name == short
        {
            return true;
        }
    }
    false
}

pub fn android_activity_route(activity: &AndroidManifestActivity, package: Option<&str>) -> String {
    let base = if let Some(stripped) = activity.name.strip_prefix('.') {
        stripped
    } else if let Some(pkg) = package
        && let Some(stripped) = activity
            .name
            .strip_prefix(pkg)
            .and_then(|rest| rest.strip_prefix('.'))
    {
        stripped
    } else {
        activity.name.as_str()
    };
    let clean: String = base
        .chars()
        .map(|c| {
            if c == '/' || c.is_ascii_whitespace() {
                '_'
            } else {
                c
            }
        })
        .collect();
    if clean.is_empty() {
        "/activity".to_owned()
    } else {
        format!("/{clean}")
    }
}

pub fn parse_adb_devices(output: &str) -> Vec<AndroidDevice> {
    let mut devices = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("List of devices") || trimmed.starts_with('*')
        {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(serial) = parts.next() else {
            continue;
        };
        let Some(state) = parts.next() else {
            continue;
        };
        devices.push(AndroidDevice {
            serial: serial.to_owned(),
            state: state.to_owned(),
        });
    }
    devices
}

pub fn select_online_device(
    devices: &[AndroidDevice],
    requested_serial: Option<&str>,
) -> Option<AndroidDevice> {
    if let Some(serial) = requested_serial {
        return devices
            .iter()
            .find(|d| d.serial == serial && d.state == "device")
            .cloned();
    }
    devices.iter().find(|d| d.state == "device").cloned()
}

pub fn parse_android_bounds(raw: &str) -> Option<RenderRect> {
    // Format: "[x1,y1][x2,y2]"
    let rest = raw.trim().strip_prefix('[')?;
    let (first, second) = rest.split_once("][")?;
    let second = second.strip_suffix(']')?;
    let (x1s, y1s) = first.split_once(',')?;
    let (x2s, y2s) = second.split_once(',')?;
    let x1 = x1s.trim().parse::<i32>().ok()?;
    let y1 = y1s.trim().parse::<i32>().ok()?;
    let x2 = x2s.trim().parse::<i32>().ok()?;
    let y2 = y2s.trim().parse::<i32>().ok()?;
    Some(RenderRect {
        x: x1,
        y: y1,
        width: (x2 - x1).max(0),
        height: (y2 - y1).max(0),
    })
}

fn unescape_xml(raw: &str) -> String {
    raw.replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

fn normalize_android_class(class_name: &str) -> (&'static str, Option<&'static str>) {
    let short = class_name.rsplit('.').next().unwrap_or(class_name);
    match short {
        "Button" | "ImageButton" | "MaterialButton" | "AppCompatButton" => {
            ("button", Some("button"))
        }
        "TextView" | "AppCompatTextView" | "MaterialTextView" => ("text", Some("text")),
        "EditText" | "AppCompatEditText" | "TextInputEditText" => ("input", Some("textbox")),
        "ImageView" | "AppCompatImageView" => ("img", Some("img")),
        "CheckBox" | "AppCompatCheckBox" | "MaterialCheckBox" => ("checkbox", Some("checkbox")),
        "Switch" | "SwitchCompat" | "SwitchMaterial" => ("switch", Some("switch")),
        "RadioButton" => ("radio", Some("radio")),
        "RecyclerView" | "ListView" => ("list", Some("list")),
        "ScrollView" | "HorizontalScrollView" | "NestedScrollView" => ("scroll", Some("region")),
        "Toolbar" | "ActionBar" => ("header", Some("banner")),
        "ComposeView" | "AndroidComposeView" => ("compose-view", Some("region")),
        "View" | "ViewGroup" | "FrameLayout" | "LinearLayout" | "ConstraintLayout"
        | "RelativeLayout" | "CardView" => ("view", None),
        _ => ("view", None),
    }
}

fn parse_xml_attributes(tag_body: &str) -> BTreeMap<String, String> {
    let mut attrs = BTreeMap::new();
    let bytes = tag_body.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] == b'/' {
            break;
        }
        let key_start = i;
        while i < bytes.len() && bytes[i] != b'=' && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let key = &tag_body[key_start..i];
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'=') {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let quote = bytes[i];
        if quote != b'"' && quote != b'\'' {
            while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            continue;
        }
        i += 1;
        let val_start = i;
        while i < bytes.len() && bytes[i] != quote {
            i += 1;
        }
        let val = &tag_body[val_start..i];
        if i < bytes.len() {
            i += 1;
        }
        if !key.is_empty() {
            attrs.insert(key.to_owned(), unescape_xml(val));
        }
    }
    attrs
}

pub fn parse_uiautomator_xml(xml: &str) -> Vec<RenderNodeSnapshot> {
    let mut nodes = Vec::new();
    let mut id_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut parent_stack: Vec<Option<String>> = Vec::new();

    let mut pos = 0;
    while let Some(rel_lt) = xml[pos..].find('<') {
        let lt = pos + rel_lt;
        let Some(rel_gt) = xml[lt..].find('>') else {
            break;
        };
        let gt = lt + rel_gt;
        let token = xml[lt + 1..gt].trim();
        pos = gt + 1;

        if token.starts_with("?xml") || token.starts_with('!') || token.starts_with("hierarchy") {
            continue;
        }
        if token.starts_with("/node") {
            parent_stack.pop();
            continue;
        }
        let Some(rest) = token.strip_prefix("node") else {
            continue;
        };
        if !rest.is_empty() && !rest.starts_with(|c: char| c.is_ascii_whitespace() || c == '/') {
            continue;
        }
        let self_closing = rest.trim_end().ends_with('/');
        let attr_str = rest.trim_end().trim_end_matches('/');
        let raw_attrs = parse_xml_attributes(attr_str);

        let rect = raw_attrs
            .get("bounds")
            .and_then(|b| parse_android_bounds(b))
            .unwrap_or(RenderRect {
                x: 0,
                y: 0,
                width: 0,
                height: 0,
            });
        let class_name = raw_attrs
            .get("class")
            .map(String::as_str)
            .unwrap_or("android.view.View");
        let (tag, base_role) = normalize_android_class(class_name);
        let text = raw_attrs
            .get("text")
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                raw_attrs
                    .get("content-desc")
                    .filter(|s| !s.trim().is_empty())
            })
            .cloned()
            .unwrap_or_default();
        let resource_id = raw_attrs
            .get("resource-id")
            .filter(|s| !s.is_empty())
            .cloned();
        let clickable = raw_attrs.get("clickable").map(String::as_str) == Some("true");
        let checkable = raw_attrs.get("checkable").map(String::as_str) == Some("true");
        let meaningful =
            !text.is_empty() || resource_id.is_some() || clickable || checkable || tag != "view";

        let emitted_id = if meaningful && rect.width > 0 && rect.height > 0 {
            let key_base = resource_id
                .as_deref()
                .and_then(|r| r.rsplit('/').next())
                .filter(|s| !s.is_empty())
                .unwrap_or(tag)
                .to_owned();
            let count = id_counts.entry(key_base.clone()).or_insert(0);
            let id = format!("{key_base}#{count}");
            *count += 1;

            let parent_id = parent_stack.iter().rev().find_map(|entry| entry.clone());
            let role = base_role
                .map(str::to_owned)
                .or_else(|| clickable.then(|| "button".to_owned()));

            let mut attributes = BTreeMap::new();
            attributes.insert("class".into(), class_name.to_owned());
            if let Some(rid) = resource_id {
                attributes.insert("resourceId".into(), rid);
            }
            for (xml_key, attr_key) in [
                ("package", "package"),
                ("content-desc", "contentDesc"),
                ("clickable", "clickable"),
                ("enabled", "enabled"),
                ("checkable", "checkable"),
                ("checked", "checked"),
                ("focused", "focused"),
                ("selected", "selected"),
            ] {
                if let Some(val) = raw_attrs.get(xml_key).filter(|v| !v.is_empty()) {
                    attributes.insert(attr_key.into(), val.clone());
                }
            }

            nodes.push(RenderNodeSnapshot {
                id: id.clone(),
                tag: tag.into(),
                role,
                text,
                rect,
                style: BTreeMap::new(),
                parent_id,
                box_model: None,
                attributes,
            });
            Some(id)
        } else {
            None
        };

        if !self_closing {
            parent_stack.push(emitted_id);
        }
    }
    nodes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diff::diff_render_trees;

    #[test]
    fn keeps_checked_state_for_an_unnamed_checkable_view() {
        let xml = r#"<hierarchy>
          <node class="android.view.View" checkable="true" checked="false" bounds="[8,16][48,56]" />
          <node class="android.view.View" checkable="false" checked="false" bounds="[8,64][48,104]" />
        </hierarchy>"#;
        let nodes = parse_uiautomator_xml(xml);
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].attributes["checkable"], "true");
        assert_eq!(nodes[0].attributes["checked"], "false");
    }

    #[test]
    fn parses_adb_devices_and_selects_online_device() {
        let output = "\
List of devices attached
emulator-5554\tdevice
emulator-5556\toffline
R5CR123456\tunauthorized
";
        let devices = parse_adb_devices(output);
        assert_eq!(devices.len(), 3);
        assert_eq!(
            select_online_device(&devices, None).map(|d| d.serial),
            Some("emulator-5554".into())
        );
        assert_eq!(select_online_device(&devices, Some("emulator-5556")), None);
        assert_eq!(select_online_device(&[], None), None);
    }

    #[test]
    fn parses_uiautomator_xml_and_diffs_through_shared_diff_render_trees() {
        let xml_before = r#"<?xml version='1.0' encoding='UTF-8' standalone='yes' ?>
<hierarchy rotation="0">
  <node index="0" text="" resource-id="com.example.shop:id/root" class="android.widget.FrameLayout" package="com.example.shop" clickable="false" enabled="true" bounds="[0,0][1080,2400]">
    <node index="0" text="Checkout &amp; Pay" resource-id="com.example.shop:id/title" class="android.widget.TextView" package="com.example.shop" clickable="false" enabled="true" bounds="[48,120][640,200]" />
    <node index="1" text="Pay $29" resource-id="com.example.shop:id/pay_btn" class="android.widget.Button" package="com.example.shop" clickable="true" enabled="true" bounds="[48,2100][1032,2244]" />
  </node>
</hierarchy>"#;

        let xml_after = r#"<?xml version='1.0' encoding='UTF-8' standalone='yes' ?>
<hierarchy rotation="0">
  <node index="0" text="" resource-id="com.example.shop:id/root" class="android.widget.FrameLayout" package="com.example.shop" clickable="false" enabled="true" bounds="[0,0][1080,2400]">
    <node index="0" text="Checkout &amp; Pay" resource-id="com.example.shop:id/title" class="android.widget.TextView" package="com.example.shop" clickable="false" enabled="true" bounds="[48,120][640,200]" />
    <node index="1" text="Pay $39" resource-id="com.example.shop:id/pay_btn" class="android.widget.Button" package="com.example.shop" clickable="true" enabled="true" bounds="[48,2100][1032,2244]" />
  </node>
</hierarchy>"#;

        let before = parse_uiautomator_xml(xml_before);
        let after = parse_uiautomator_xml(xml_after);
        assert_eq!(before.len(), 3);
        assert_eq!(before[1].id, "title#0");
        assert_eq!(before[1].text, "Checkout & Pay");
        assert_eq!(before[1].parent_id.as_deref(), Some("root#0"));
        assert_eq!(before[2].id, "pay_btn#0");
        assert_eq!(before[2].tag, "button");
        assert_eq!(before[2].rect.height, 144);
        assert_eq!(
            before[2].attributes.get("clickable").map(String::as_str),
            Some("true")
        );

        let diff = diff_render_trees(&before, &after, true);
        assert_eq!(diff.text_changed, 1);
        assert_eq!(diff.changes.len(), 1);
        assert_eq!(diff.changes[0].id, "pay_btn#0");
        assert_eq!(diff.changes[0].before_text.as_deref(), Some("Pay $29"));
        assert_eq!(diff.changes[0].after_text.as_deref(), Some("Pay $39"));
    }

    #[test]
    fn parses_android_manifest_activities_with_lines_launcher_and_limitations() {
        let xml = r#"<manifest xmlns:android="http://schemas.android.com/apk/res/android">
    <application android:theme="@android:style/Theme.Material.Light.NoActionBar">
        <!-- <activity android:name=".CommentedActivity" android:exported="true" /> -->
        <activity android:name=".MainActivity" android:exported="true">
            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LAUNCHER" />
            </intent-filter>
        </activity>
        <activity android:name=".SettingsActivity" android:exported="true" />
        <activity android:name="sh.dui.fixture.LegacyActivity" />
        <activity android:name="${dynamicActivity}" />
        <activity android:name=".DisabledActivity" android:enabled="false" />
        <activity-alias android:name=".AliasActivity" android:targetActivity=".MainActivity" />
    </application>
</manifest>"#;

        let parsed =
            parse_android_manifest(xml, "src/main/AndroidManifest.xml", Some("sh.dui.fixture"));
        assert_eq!(parsed.package.as_deref(), Some("sh.dui.fixture"));
        assert_eq!(parsed.activities.len(), 3);
        assert_eq!(parsed.limitations.len(), 2);

        assert_eq!(parsed.activities[0].name, ".MainActivity");
        assert_eq!(
            parsed.activities[0].component.as_deref(),
            Some("sh.dui.fixture/.MainActivity")
        );
        assert_eq!(
            parsed.activities[0].class_name.as_deref(),
            Some("sh.dui.fixture.MainActivity")
        );
        assert_eq!(parsed.activities[0].line, 4);
        assert_eq!(parsed.activities[0].exported, Some(true));
        assert!(parsed.activities[0].launcher);

        assert_eq!(parsed.activities[1].name, ".SettingsActivity");
        assert_eq!(parsed.activities[1].line, 10);
        assert!(!parsed.activities[1].launcher);

        assert_eq!(parsed.activities[2].name, "sh.dui.fixture.LegacyActivity");
        assert_eq!(
            parsed.activities[2].component.as_deref(),
            Some("sh.dui.fixture/.LegacyActivity")
        );
        assert_eq!(parsed.activities[2].line, 11);

        assert!(android_activity_matches(
            &parsed.activities[1],
            "sh.dui.fixture/.SettingsActivity"
        ));
        assert!(android_activity_matches(
            &parsed.activities[1],
            "sh.dui.fixture/sh.dui.fixture.SettingsActivity"
        ));
        assert!(!android_activity_matches(
            &parsed.activities[1],
            "sh.dui.fixture/.MainActivity"
        ));
        assert_eq!(
            android_activity_route(&parsed.activities[1], parsed.package.as_deref()),
            "/SettingsActivity"
        );
        assert_eq!(
            android_activity_route(&parsed.activities[2], parsed.package.as_deref()),
            "/LegacyActivity"
        );
    }

    #[test]
    fn parses_static_gradle_android_package_and_ignores_comments_and_templates() {
        let kts = r#"
android {
    // applicationId = "com.commented.ignored"
    /* namespace = "com.block.ignored" */
    namespace = "sh.dui.fixture"
    defaultConfig {
        applicationId = "sh.dui.fixture.app"
    }
}
"#;
        assert_eq!(
            parse_gradle_android_package(kts).as_deref(),
            Some("sh.dui.fixture.app")
        );

        let groovy_ns_only = r#"
android {
    namespace 'com.example.shop'
    defaultConfig {
        applicationId "${dynamicId}"
    }
}
"#;
        assert_eq!(
            parse_gradle_android_package(groovy_ns_only).as_deref(),
            Some("com.example.shop")
        );
        assert_eq!(
            parse_gradle_android_package(r#"android { namespace = "com.example.inline" }"#)
                .as_deref(),
            Some("com.example.inline")
        );
    }
}
