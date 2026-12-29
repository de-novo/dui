//! Extract facts through the declarative rule packs (#63) and apply the version policy.
//!
//! The packages are small stand-ins. Each has only the types that its rule matches.
use super::{BTreeSet, Case, Result, Value, array, copy, env, fs, json, link, path, string};

const ROUTER: &str = "export declare function createBrowserRouter(routes: { path: string }[]): unknown;\nexport declare function useSearchParams(): [URLSearchParams, (next: URLSearchParams) => void];\n";
const ZUSTAND: &str = "export declare function create<T>(init: () => T): T;\n";
/// Name, version and types of each installed library.
const PACKAGES: [(&str, &str, &str); 7] = [
    ("zustand", "5.1.0", ZUSTAND),
    (
        "@reduxjs/toolkit",
        "2.15.0",
        "export declare function createSlice<S>(cfg: { name: string; initialState: S }): { initialState: S };\n",
    ),
    (
        "jotai",
        "3.0.2",
        "export declare function atom<T>(initial: T): { init: T };\n",
    ),
    (
        "xstate",
        "5.33.4",
        "export declare function createMachine<S extends string>(cfg: { initial: S }): { value: S };\n",
    ),
    (
        "react-hook-form",
        "7.92.0",
        "export declare function useForm<T>(): { formState: { isSubmitting: boolean }; values: T };\n",
    ),
    (
        "valibot",
        "1.5.0",
        "export declare function picklist<const T extends readonly string[]>(opts: T): { options: T };\n",
    ),
    ("react-router", "8.5.2", ROUTER),
];

fn install(c: &Case, name: &str, version: &str, types: &str) -> Result {
    let dir = c.site.join("node_modules").join(name);
    fs::create_dir_all(&dir)?;
    let mut package = json!({"name":name,"version":version,"types":"index.d.ts","main":"index.js"});
    if name == "valibot" {
        // Strict exports that hide `./package.json`, as in valibot 1.x (#90).
        package["exports"] = json!({".":{"types":"./index.d.ts","default":"./index.js"}});
    }
    fs::write(dir.join("package.json"), package.to_string())?;
    fs::write(dir.join("index.d.ts"), types)?;
    fs::write(dir.join("index.js"), "export {};\n")?;
    Ok(())
}

struct Facts(Vec<Value>);
impl Facts {
    fn any(&self, fields: &[(&str, &str)]) -> Option<&Value> {
        self.0
            .iter()
            .find(|fact| fields.iter().all(|(key, value)| fact[*key] == *value))
    }
    fn require(&self, fields: &[(&str, &str)]) {
        assert!(
            self.any(fields).is_some(),
            "missing {fields:?}: {:?}",
            self.0
        );
    }
    /// A control with these fields among its mutable ones.
    fn control(&self, package: &str, label: &str, role: Option<&str>, names: &[&str]) -> &Value {
        self.0
            .iter()
            .find(|fact| {
                fact["kind"] == "control"
                    && fact["package"] == package
                    && fact["label"] == label
                    && role.is_none_or(|role| fact["ariaRole"] == role)
                    && names.iter().all(|name| {
                        fact["fields"]
                            .as_array()
                            .is_some_and(|fields| fields.iter().any(|field| field["name"] == *name))
                    })
            })
            .unwrap_or_else(|| panic!("missing {package} {label} {names:?}: {:?}", self.0))
    }
}

pub(super) fn check(c: &Case) -> Result<Value> {
    let template = env::current_dir()?.join("fixtures/toggle");
    copy(&template, &c.site)?;
    let modules = c.site.join("node_modules");
    fs::create_dir(&modules)?;
    for name in ["typescript", "react", "react-dom", "vite", "@types"] {
        let installed = template.join("node_modules").join(name).canonicalize()?;
        link(&installed, &modules.join(name))?;
    }
    for (name, version, types) in PACKAGES {
        install(c, name, version, types)?;
    }
    fs::write(c.site.join("main.tsx"), include_str!("rules.tsx"))?;
    let manifest = c.manifest(json!({"tsconfig":"tsconfig.json","path":"/","widths":[375]}))?;
    let scan = || c.run(&["scan", path(&c.site), path(&manifest)]);
    let facts = |scan: &Value| Facts(array(&scan["facts"]).to_vec());

    let found = facts(&scan()?);
    let stores: BTreeSet<_> = found
        .0
        .iter()
        .filter(|fact| fact["kind"] == "store")
        .filter_map(|fact| fact["package"].as_str())
        .collect();
    for name in ["zustand", "@reduxjs/toolkit", "jotai"] {
        assert!(stores.contains(name), "missing {name} store: {stores:?}");
    }
    found.require(&[("kind", "machine"), ("package", "xstate")]);
    found.require(&[("kind", "form"), ("package", "react-hook-form")]);
    found.require(&[("kind", "schema"), ("label", "picklist")]);
    let router = |found: &Facts| {
        found.require(&[("kind", "route"), ("label", "createBrowserRouter")]);
        found.require(&[("kind", "searchParam"), ("label", "step")]);
    };
    router(&found);

    // Controls come from React and HTML or WAI-ARIA, not from a component library.
    let drawer = found.control("react", "Drawer", None, &["open", "variant"]);
    let field = |name: &str| super::find(&drawer["fields"], "name", name);
    assert_eq!(field("open")["type"], "boolean");
    assert_eq!(field("variant")["shape"]["kind"], "union");
    assert!(
        found
            .any(&[("kind", "control"), ("label", "StaticBadge")])
            .is_none(),
        "literal props are not mutable controls"
    );
    found.control("html-aria", "dialog", None, &["open"]);
    found.control("html-aria", "button", None, &["aria-expanded", "disabled"]);
    found.control("html-aria", "div", Some("tabpanel"), &["aria-hidden"]);

    // Newer majors of ecosystem libraries do not block a scan.
    install(
        c,
        "@radix-ui/react-select",
        "2.4.1",
        "export declare function Root(props: { value?: string; open?: boolean }): unknown;\n",
    )?;
    install(
        c,
        "@radix-ui/react-dropdown-menu",
        "2.2.0",
        "export declare function Root(props: { open?: boolean }): unknown;\n",
    )?;
    install(c, "react-router", "7.18.5", ROUTER)?;
    let compatible = scan()?;
    for (name, version) in [
        ("react-router", "7.18.5"),
        ("@radix-ui/react-select", "2.4.1"),
        ("@radix-ui/react-dropdown-menu", "2.2.0"),
    ] {
        assert_eq!(compatible["versions"][name], version, "{name}");
    }
    router(&facts(&compatible));

    // Older ones are noted and the compiler's types still decide.
    install(c, "react-router", "6.30.0", ROUTER)?;
    install(c, "zustand", "4.5.0", ZUSTAND)?;
    let older = scan()?;
    let notes: BTreeSet<_> = array(&older["versionNotes"])
        .iter()
        .map(|note| string(&note["package"]))
        .collect();
    for name in ["zustand", "react-router"] {
        assert!(notes.contains(name), "missing version note: {notes:?}");
    }

    // React itself has a hard minimum: 17 has no `useId`.
    remove_link(&modules.join("react"))?;
    install(
        c,
        "react",
        "17.0.2",
        "export declare function useState<T>(v: T): [T, (x: T) => void];\n",
    )?;
    let reply = c.expect(&[], &["scan", path(&c.site), path(&manifest)], 4)?;
    let text = if reply.stdout.is_empty() {
        &reply.stderr
    } else {
        &reply.stdout
    };
    let rejected: Value = serde_json::from_str(text.trim())?;
    assert_eq!(rejected["status"], "unsupported");
    assert!(
        string(&rejected["reason"]).contains("react requires stable 18.x+; found 17.0.2"),
        "{rejected}"
    );
    Ok(json!({
        "ok": true,
        "stores": stores,
        "machine": true,
        "form": true,
        "schema": true,
        "router": true,
        "reactRouter7": "7.18.5",
        "radixSelect2": "2.4.1",
        "ecosystemNonBlocking": true,
        "coreRuntimeRejected": true,
    }))
}

fn remove_link(link: &std::path::Path) -> Result {
    #[cfg(unix)]
    fs::remove_file(link)?;
    #[cfg(windows)]
    fs::remove_dir(link)?;
    Ok(())
}
