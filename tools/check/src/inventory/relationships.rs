//! Follow explicit relationships without treating the declaring type's
//! evidence as support for one of its members or the other way around.
use super::{Map, Set, facts::Declaration};

#[derive(Default)]
pub struct Relationships {
    // Swift USRs already encode module and symbol. Include platform to keep
    // UIKit, AppKit and per-target availability and overloads separate.
    swift: Map<(String, String), Option<String>>,
    fields: Map<(String, String), Option<String>>,
    jvm_types: Map<(String, String, String), Option<String>>,
    gtk: Map<String, Option<String>>,
    winui: Map<String, Option<String>>,
}

fn remember<K: Ord>(index: &mut Map<K, Option<String>>, k: K, d: &Declaration) {
    // Two different rows with one lookup key make it unsafe to choose either.
    index
        .entry(k)
        .and_modify(|p| *p = None)
        .or_insert_with(|| Some(d.id.clone()));
}

fn field(d: &Declaration) -> Option<(String, String)> {
    let (path, _) = d.identity.rsplit_once("#L")?;
    Some((path.into(), d.path.clone()))
}

impl Relationships {
    pub fn observe(&mut self, d: &Declaration) {
        match (d.platform.as_str(), d.kind.as_str()) {
            ("Compose", "compose-type") | ("Android", "android-type") => remember(
                &mut self.jvm_types,
                (d.platform.clone(), d.source.clone(), d.identity.clone()),
                d,
            ),
            ("iOS" | "macOS", kind) if kind.starts_with("swift.") => {
                remember(&mut self.swift, (d.platform.clone(), d.identity.clone()), d);
            }
            ("GTK", "gir-property") => remember(&mut self.gtk, d.path.clone(), d),
            ("WinUI", "winui-property") => remember(&mut self.winui, d.path.clone(), d),
            ("Flutter", "dart-field") if d.attributes["static"] != true => {
                if let Some(key) = field(d) {
                    remember(&mut self.fields, key, d);
                }
            }
            _ => (),
        }
    }

    pub fn related(&self, d: &Declaration) -> Set<String> {
        let a = &d.attributes;
        let mut matches = Set::new();
        let mut add = |result: Option<&Option<String>>| {
            if let Some(Some(id)) = result
                && id != &d.id
            {
                matches.insert(id.clone());
            }
        };
        match (d.platform.as_str(), d.kind.as_str()) {
            ("Compose", "compose-ctor" | "compose-method" | "compose-field" | "kotlin-member")
            | ("Android", "android-ctor" | "android-method" | "android-field") => {
                if let Some((owner, _)) = d.identity.split_once('#') {
                    add(self
                        .jvm_types
                        .get(&(d.platform.clone(), d.source.clone(), owner.into())));
                }
            }
            ("iOS" | "macOS", kind) if kind.starts_with("swift.") => {
                for k in ["relations", "owners", "declaredTypes", "returns"] {
                    for r in a[k].as_array().into_iter().flatten() {
                        let id = if r.is_array() {
                            r[1].as_str()
                        } else {
                            r["id"].as_str()
                        };
                        if let Some(usr) = id {
                            add(self.swift.get(&(d.platform.clone(), usr.into())));
                        }
                    }
                }
            }
            ("GTK", "gir-method") => {
                for (flag, key) in [("getPair", "getProperty"), ("setPair", "setProperty")] {
                    if a[flag] == true
                        && let Some(name) = a[key].as_str()
                        && let Some((owner, _)) = d.path.rsplit_once('.')
                    {
                        add(self.gtk.get(&format!("{owner}.{name}")));
                    }
                }
            }
            ("WinUI", "winui-identifier") => {
                if let Some(name) = a["pairedProperty"].as_str() {
                    add(self.winui.get(name));
                }
            }
            ("Flutter", "dart-parameter") if a["fieldFormal"] == true => {
                if let Some(key) = field(d) {
                    add(self.fields.get(&key));
                }
            }
            _ => (),
        }
        matches
    }
}

#[cfg(test)]
mod tests {
    use super::{super::tests::row, Relationships};
    use serde_json::json;

    #[test]
    fn jvm_owner_requires_archive_and_exact_binary_name() {
        let mut links = Relationships::default();
        let method = row("Compose", "compose-method", "a.A.B.f", "a.A$B#f:()I");
        let owner = row("Compose", "compose-type", "a.A.B", "a.A$B");
        let mut other = row("Compose", "compose-type", "a.A.B", "a.A$B");
        other.source = "other.aar".into();
        other.id = other.fingerprint().expect("different archive");
        links.observe(&other);
        links.observe(&row("Compose", "compose-type", "a.A.B", "a.A.B"));
        links.observe(&row("Android", "android-type", "a.A.B", "a.A$B"));
        assert!(links.related(&method).is_empty());
        links.observe(&owner);
        assert_eq!(links.related(&method), [owner.id].into());
    }

    #[test]
    fn explicit_target_is_local_to_the_receiver_and_edition() {
        for (platform, target_kind, path, source_kind, source, a) in [
            (
                "GTK",
                "gir-property",
                "Box.side",
                "gir-method",
                "Box.set_side",
                json!({"setPair":true,"setProperty":"side"}),
            ),
            (
                "Flutter",
                "dart-field",
                "ui.Box.side",
                "dart-parameter",
                "ui.Box.side",
                json!({"fieldFormal":true}),
            ),
            (
                "WinUI",
                "winui-property",
                "UI.Box.Side",
                "winui-identifier",
                "UI.Box.SideProperty",
                json!({"pairedProperty":"UI.Box.Side"}),
            ),
        ] {
            let mut links = Relationships::default();
            let mut start = row(platform, source_kind, source, "api#L1");
            start.attributes = a;
            let mut target = row(platform, target_kind, path, "api#L2");
            let sibling = row(platform, target_kind, &format!("Other.{path}"), "api#L2");
            links.observe(&sibling);
            assert!(links.related(&start).is_empty());
            links.observe(&target);
            assert_eq!(links.related(&start), [target.id.clone()].into());
            target.id.push('X');
            links.observe(&target);
            assert!(links.related(&start).is_empty());
        }
    }

    #[test]
    fn swift_owner_and_return_type_require_an_unambiguous_same_platform_usr() {
        let mut links = Relationships::default();
        let ios = row("iOS", "swift.struct", "UI.T", "usr");
        let mac = row("macOS", "swift.struct", "UI.T", "usr");
        let mut owner = row("macOS", "swift.method", "UI.T.create()", "make");
        owner.attributes =
            json!({"owners":[["memberOf","usr"]],"returns":[{"id":"usr","name":"T"}]});
        links.observe(&ios);
        assert!(links.related(&owner).is_empty());
        links.observe(&mac);
        assert_eq!(links.related(&owner), [mac.id].into());
        links.observe(&row("macOS", "swift.struct", "Other.T", "usr"));
        assert!(links.related(&owner).is_empty());
    }
}
