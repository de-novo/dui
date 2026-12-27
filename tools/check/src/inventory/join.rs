//! Name equality is deliberately insufficient for methods, aliases, imported
//! declarations, inherited members and properties of anonymous QML groups.
use super::{Map, Set, facts::Declaration};
use serde_json::Value;

#[derive(Debug, Ord, PartialOrd, Eq, PartialEq)]
struct Key(String, String, String, String);

fn key(platform: &str, kind: &str, path: &str, owner: &str) -> Key {
    Key(platform.into(), kind.into(), path.into(), owner.into())
}

fn starting_point(d: &Declaration) -> Option<Key> {
    let (platform, kind, path) = (d.platform.as_str(), d.kind.as_str(), d.path.as_str());
    let mut identity = "";
    match (platform, kind) {
        ("iOS" | "macOS", member) if member.starts_with("swift.") => identity = &d.identity,
        ("ReactNative", "field") => identity = &d.identity,
        ("Compose", "method" | "modifier" | "ctor") => {
            let shape = &d.attributes["signature"];
            if !shape.is_object() {
                return None;
            }
            let kind = if kind == "ctor" {
                "constructor"
            } else {
                "function"
            };
            return Some(key(platform, kind, path, &shape.to_string()));
        }
        ("Compose", "property") => (),
        ("Compose", "kotlin-property") => identity = &d.identity,
        ("Web", "css")
        | ("Android", "attribute" | "type")
        | ("GTK", "css" | "property")
        | ("Qt", "property")
        | ("GPUI", "field")
        | ("WinUI", "member" | "type")
        | ("Flutter", "dartdoc-16" | "dartdoc-3" | "dartdoc-5") => (),
        // Android documentation exposes source signatures. Compare the complete
        // erased argument names to SDK descriptors, without guessing generic types.
        ("Android", "method") => return java_signature(d),
        _ => return None,
    }
    Some(key(platform, kind, path, identity))
}

fn java_signature(d: &Declaration) -> Option<Key> {
    let (name, rest) = d.identity.split_once('(')?;
    if d.path.rsplit('.').next() != Some(name) {
        return None;
    }
    let list = rest.strip_suffix(')')?.replace("%20", " ");
    let mut args = String::new();
    if !list.is_empty() {
        for arg in list.split(',') {
            let mut ty = arg.trim();
            if let Some(element) = ty.strip_suffix("...") {
                ty = element;
                args.push('[');
            }
            while let Some(element) = ty.strip_suffix("[]") {
                ty = element;
                args.push('[');
            }
            let code = match ty {
                "boolean" => "Z",
                "byte" => "B",
                "char" => "C",
                "short" => "S",
                "int" => "I",
                "long" => "J",
                "float" => "F",
                "double" => "D",
                full if full.contains('.')
                    && full
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_.$".contains(&b)) =>
                {
                    args.push('L');
                    args.push_str(&full.replace('.', "/"));
                    ";"
                }
                _ => return None,
            };
            args.push_str(code);
        }
    }
    Some(key("Android", "method", &d.path, &args.replace('$', "/")))
}

#[derive(Default)]
pub struct Index {
    keys: Map<Key, Vec<String>>,
    pub anchor_types: Set<String>,
    android: Map<Key, Set<String>>,
}

impl Index {
    pub fn insert(&mut self, d: &Declaration) {
        if let Some(k) = starting_point(d) {
            self.keys.entry(k).or_default().push(d.id.clone());
        }
    }

    // A grouped property has no QML receiver of its own. Consult the
    // exported Item first, regardless of declaration order in the SDK.
    pub fn observe(&mut self, d: &Declaration) {
        if let Some(k) = android_member(d) {
            self.android
                .entry(k)
                .or_default()
                .insert(d.identity.clone());
        }
        if d.platform == "Qt"
            && d.kind == "qml-property"
            && item(&d.attributes)
            && d.path.ends_with(".anchors")
            && let Some(ty) = d.attributes["type"].as_str()
        {
            self.anchor_types.insert(ty.into());
        }
    }

    pub fn candidates(&self, d: &Declaration) -> &[String] {
        let path = d.path.as_str();
        let sdk = d.platform.as_str();
        let attr = &d.attributes;
        let name = match (sdk, d.kind.as_str()) {
            ("iOS" | "macOS", kind) if kind.starts_with("swift.") => {
                key(sdk, kind, path, &d.identity)
            }
            ("ReactNative", "rn-field") => key(
                sdk,
                "field",
                path,
                attr["declaredBy"].as_str().unwrap_or(""),
            ),
            ("GPUI", "gpui-field") => key(sdk, "field", path, ""),
            ("Compose", _) => {
                let Some(exact) = kotlin(d, &self.keys) else {
                    return &[];
                };
                exact
            }
            ("Android", "android-attr" | "android-manifest") => key(sdk, "attribute", path, ""),
            ("Android", "android-method" | "android-ctor" | "android-type") => {
                let Some(k) = android_member(d) else {
                    return &[];
                };
                if self.android.get(&k).is_some_and(|ids| ids.len() > 1) {
                    return &[];
                }
                k
            }
            ("GTK", "gir-property") => key(sdk, "property", path, ""),
            ("GTK", "gtk-css") | ("Web", "css-property") => key(sdk, "css", path, ""),
            ("Qt", "qml-property") => {
                let Some((owner, member)) = path.rsplit_once('.') else {
                    return &[];
                };
                let base = if item(attr) {
                    "Item"
                } else if self.anchor_types.contains(owner) {
                    "Item.anchors"
                } else {
                    return &[];
                };
                key(sdk, "property", &format!("{base}.{member}"), "")
            }
            ("WinUI", "winui-property" | "winui-type") => {
                let Some(short) = path.strip_prefix("Microsoft.UI.Xaml.") else {
                    return &[];
                };
                key(
                    sdk,
                    if d.kind == "winui-type" {
                        "type"
                    } else {
                        "member"
                    },
                    short,
                    "",
                )
            }
            ("Flutter", "dart-field" | "dart-getter" | "dart-setter") => {
                key(sdk, "dartdoc-16", path, "")
            }
            ("Flutter", "dart-class") => key(
                sdk,
                if attr["kind"] == "enum" {
                    "dartdoc-5"
                } else {
                    "dartdoc-3"
                },
                path,
                "",
            ),
            _ => return &[],
        };
        self.keys.get(&name).map_or(&[], Vec::as_slice)
    }
}

// Class file names separate nested types with '$'. Android API anchors
// use dots for both package and class separators. Compare the whole name
// and reject all collisions, including two bridge methods with one signature.
fn android_member(d: &Declaration) -> Option<Key> {
    if d.platform != "Android" {
        return None;
    }
    let path = match d.kind.as_str() {
        "android-type" => return Some(key("Android", "type", &d.path, "")),
        "android-method" => d.path.clone(),
        "android-ctor" => {
            let owner = d.path.strip_suffix(".<init>")?;
            format!("{owner}.{}", owner.rsplit('.').next()?)
        }
        _ => return None,
    };
    let (args, _) = d.attributes["descriptor"]
        .as_str()?
        .strip_prefix('(')?
        .split_once(')')?;
    Some(key("Android", "method", &path, &args.replace('$', "/")))
}

fn kotlin(d: &Declaration, index: &Map<Key, Vec<String>>) -> Option<Key> {
    let k = &d.attributes["kotlin"];
    if !k["public"].as_bool()? {
        return None;
    }
    let owner = k["owner"].as_str()?;
    let id = k["member"].as_str()?;
    let receiver = k["receiver"].as_str()?;
    let path = format!("{owner}.{id}");
    let role = k["role"].as_str()?;
    match role {
        "val" | "var" if receiver.is_empty() => {
            // Only the named property on this exact public declaring type.
            // Receiver-dependent extension properties require a separate key.
            let primary = key("Compose", "property", &path, "");
            if index.contains_key(&primary) {
                return Some(primary);
            }
            let (_, sig) = d.identity.split_once('#')?;
            let (getter, _) = sig.split_once(":()")?;
            Some(key(
                "Compose",
                "kotlin-property",
                &path,
                &format!("{getter}()"),
            ))
        }
        "function" | "constructor" => {
            let (path, result) = if role == "constructor" {
                (format!("{owner}.{}", owner.rsplit('.').next()?), "")
            } else {
                (path, k["result"].as_str()?)
            };
            let args = k["arguments"].as_array()?;
            let shape = serde_json::json!({"arguments":args,"receiver":receiver,"result":result});
            Some(key("Compose", role, &path, &shape.to_string()))
        }
        _ => None,
    }
}

fn item(attr: &Value) -> bool {
    attr["receivers"]
        .as_array()
        .is_some_and(|a| a.iter().any(|x| x == "QtQuick/Item"))
}
