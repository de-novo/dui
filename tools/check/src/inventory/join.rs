//! Name equality is deliberately insufficient for methods, aliases, imported
//! declarations, inherited members and properties of anonymous QML groups.
use super::{Map, Set, facts::Declaration};
use serde_json::Value;

#[cfg(test)]
mod tests;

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
        | ("GTK", "css")
        | ("Qt", "type" | "property")
        | ("GPUI", "field")
        | ("WinUI", "member" | "type") => (),
        ("Flutter", k) if k.starts_with("dartdoc-") => (),
        ("GTK", _) if d.attributes["ambiguous"] != true => {
            identity = d.attributes["cSymbol"].as_str().unwrap_or("");
        }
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
    item_groups: Map<String, Set<String>>,
    qml_types: Map<String, Set<String>>,
    dart_sites: Map<Key, DartSites>,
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
        if d.platform == "Flutter"
            && let Some(k) = flutter(d)
        {
            self.dart_sites.entry(k).or_default().record(d);
        }
        if d.platform == "Qt" && d.kind == "qml-type" {
            for export in qml_exports(d) {
                self.qml_types
                    .entry(export)
                    .or_default()
                    .insert(d.id.clone());
            }
        }
        if d.platform == "Qt"
            && d.kind == "qml-property"
            && item(&d.attributes)
            && let Some((_, group @ ("anchors" | "layer"))) = d.path.rsplit_once('.')
            && let Some(ty) = d.attributes["type"].as_str().filter(|s| !s.is_empty())
        {
            self.item_groups
                .entry(ty.into())
                .or_default()
                .insert(group.into());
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
            ("GTK", kind) if kind.starts_with("gir-") => {
                let Some(key) = gtk(d) else {
                    return &[];
                };
                key
            }
            ("GTK", "gtk-css") | ("Web", "css-property") => key(sdk, "css", path, ""),
            ("Qt", "qml-type") => {
                let mut documented = qml_exports(d).into_iter().filter_map(|export| {
                    let ids = self.qml_types.get(&export)?;
                    let k = key(sdk, "type", &export, "");
                    (ids.len() == 1 && ids.contains(&d.id) && self.keys.contains_key(&k))
                        .then_some(k)
                });
                let Some(k) = documented.next() else {
                    return &[];
                };
                if documented.next().is_some() {
                    return &[];
                }
                k
            }
            ("Qt", "qml-property") => {
                let Some((owner, member)) = path.rsplit_once('.') else {
                    return &[];
                };
                let full = if item(attr) {
                    format!("Item.{member}")
                } else if let Some(groups) = self.item_groups.get(owner)
                    && groups.len() == 1
                    && let Some(group) = groups.first()
                    && !attr["receivers"].as_array().is_some_and(|r| !r.is_empty())
                {
                    format!("Item.{group}.{member}")
                } else {
                    return &[];
                };
                key(sdk, "property", &full, "")
            }
            ("WinUI", "winui-property" | "winui-identifier" | "winui-type") => {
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
            ("Flutter", _) => {
                let Some(key) = flutter(d) else {
                    return &[];
                };
                if self.dart_sites.get(&key).is_some_and(|s| !s.unique()) {
                    return &[];
                }
                key
            }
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
    if !k["public"].as_bool()? || d.attributes["declaringClass"]["public"] == false {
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

// The offline gi-docgen index records C names on methods, GTypes and
// constants. Signals, virtual methods and properties use their owner path.
fn gtk(d: &Declaration) -> Option<Key> {
    let attr = &d.attributes;
    let kind = match d.kind.strip_prefix("gir-")? {
        "type-function" => "type_func",
        "class-method" => "class_method",
        "virtual-method" => "vfunc",
        "constructor" => "ctor",
        "enumeration" => "enum",
        "function-macro" => "function_macro",
        kind => kind,
    };
    let identity = match kind {
        "property" | "signal" | "vfunc" => "",
        "class" | "interface" | "alias" | "record" | "bitfield" | "enum" | "domain"
        | "callback" | "constant" => attr["cType"].as_str()?,
        "method" | "ctor" | "class_method" | "type_func" | "function" | "function_macro" => {
            attr["identifier"].as_str()?
        }
        _ => return None,
    };
    Some(key("GTK", kind, &d.path, identity))
}

// A Dartdoc entry includes the library. A matching short name in an
// unrelated library (or a parameter with that spelling) is insufficient.
fn flutter(d: &Declaration) -> Option<Key> {
    let a = &d.attributes;
    let mut path = d.path.clone();
    let kind = match d.kind.as_str() {
        "dart-field" if a["static"] == true && a["const"] == true => 1,
        "dart-constructor" => {
            let (base, name) = path.rsplit_once('.')?;
            let (_, owner) = base.rsplit_once('.')?;
            path = format!("{base}.{owner}.{name}");
            2
        }
        "dart-class" => match a["kind"].as_str()? {
            "class" => 3,
            "enum" => 5,
            "extension-type" => 7,
            "mixin" => 11,
            _ => return None,
        },
        "dart-function" => 8,
        "dart-method" => {
            if a["operator"] == true {
                let (base, name) = path.rsplit_once('.')?;
                path = format!("{base}.operator {name}");
            }
            10
        }
        "dart-field" | "dart-getter" | "dart-setter" => 16,
        "dart-variable" if a["const"] == true => 19,
        "dart-variable" | "dart-library-getter" | "dart-library-setter" => 20,
        "dart-alias" => 21,
        _ => return None,
    };
    Some(key("Flutter", &format!("dartdoc-{kind}"), &path, ""))
}

fn qml_exports(d: &Declaration) -> Set<String> {
    d.attributes["exports"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| {
            let (path, _) = s.as_str()?.split_once(' ')?;
            let (module, ty) = path.split_once('/')?;
            Some(format!("{module}.{ty}"))
        })
        .collect()
}

// A getter and a setter can be the two declarations of one property.
// Conditional libraries and operator overloads can also share the exact
// Dartdoc lookup path. Leave those unresolved without an identity witness.
#[derive(Default)]
struct DartSites {
    file: Option<String>,
    first: Option<String>,
    second: Option<String>,
    ambiguous: bool,
}

impl DartSites {
    fn record(&mut self, d: &Declaration) {
        let file = d
            .identity
            .rsplit_once("#L")
            .map_or(d.identity.as_str(), |(f, _)| f);
        if self.file.get_or_insert_with(|| file.to_owned()) != file {
            self.ambiguous = true;
        }
        if self.first.is_none() {
            self.first = Some(d.kind.clone());
        } else if self.second.replace(d.kind.clone()).is_some() {
            self.ambiguous = true;
        }
    }
    fn unique(&self) -> bool {
        if self.ambiguous {
            return false;
        }
        match (self.first.as_deref(), self.second.as_deref()) {
            (Some(_), None) => true,
            (Some(a), Some(b)) => matches!(
                (a, b),
                ("dart-getter", "dart-setter")
                    | ("dart-setter", "dart-getter")
                    | ("dart-library-getter", "dart-library-setter")
                    | ("dart-library-setter", "dart-library-getter")
            ),
            _ => false,
        }
    }
}
