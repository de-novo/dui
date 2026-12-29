//! Dialogs that the compiler finds are opened through their open prop, not by clicking guessed
//! triggers (#295). The app has an uncontrolled Radix dialog reached only from a menu item, a
//! native `<dialog open>`, a component with an `isOpen` prop, and a button that opens nothing.
use super::{Case, Result, Value, array, env, fs, json, link, path, sorted, string};

const TYPES: &str = r#"import type { ReactNode } from "react";
export interface DialogProps { open?: boolean; defaultOpen?: boolean; children?: ReactNode }
export function Root(props: DialogProps): ReactNode;
export function Content(props: { title: string; children?: ReactNode }): ReactNode;"#;
/// A stand-in with the contract of Radix: closed unless `open` is true.
const DIALOG: &str = r#"import { createElement } from "react";
export function Root({ open, children }) { return open ? children : null; }
export function Content({ title, children }) {
  return createElement("div", { role: "dialog", "aria-modal": "true", "aria-label": title,
    style: { position: "fixed", top: 40, left: 40, width: 320, height: 180, background: "white", border: "2px solid black" } }, children);
}"#;

pub(super) fn check(c: &Case) -> Result<Value> {
    let toggle = env::current_dir()?.join("fixtures/toggle");
    let modules = c.site.join("node_modules");
    let radix = modules.join("@radix-ui/react-dialog");
    fs::create_dir_all(&radix)?;
    for entry in fs::read_dir(toggle.join("node_modules"))? {
        let entry = entry?;
        link(&entry.path(), &modules.join(entry.file_name()))?;
    }
    let package = json!({"name":"@radix-ui/react-dialog","version":"1.1.0","type":"module","main":"index.js","types":"index.d.ts"});
    let app = json!({
        "name": "fact-overlays",
        "private": true,
        "type": "module",
        "dependencies": {"react":"19.2.8","react-dom":"19.2.8","@radix-ui/react-dialog":"1.1.0"},
        "devDependencies": {"vite":"8.3.8","typescript":"7.1.2"},
    });
    for (dir, name, text) in [
        (&radix, "package.json", package.to_string()),
        (&radix, "index.d.ts", TYPES.to_owned()),
        (&radix, "index.js", DIALOG.to_owned()),
        (&c.site, "package.json", app.to_string()),
        (
            &c.site,
            "main.tsx",
            include_str!("fact-overlays/main.tsx").to_owned(),
        ),
    ] {
        fs::write(dir.join(name), text)?;
    }
    for name in ["index.html", "tsconfig.json"] {
        fs::copy(toggle.join(name), c.site.join(name))?;
    }
    let manifest = c.manifest(json!({
        "path": "/",
        "widths": [768],
        "readySelector": "main h1",
        "discoverOverlays": true,
    }))?;
    // The cells below decide, not the exit code.
    let report = c
        .execute(&[], &["run", path(&c.site), path(&manifest)])?
        .json()?;
    let mut found = Vec::new();
    for cell in array(&report["cells"]) {
        // No trigger was clicked: no capture spent time on probing for overlays.
        assert_eq!(
            cell["timing"]["overlaysMs"].as_f64().unwrap_or(0.0),
            0.0,
            "{cell}"
        );
        let overlay = &cell["overlay"];
        if overlay.is_null() {
            continue;
        }
        assert_eq!(cell["status"], "verified", "{cell}");
        assert_eq!(overlay["method"], "compiler", "{cell}");
        assert_eq!(overlay["parentPath"], "/", "{cell}");
        assert_eq!(overlay["source"][0]["file"], "main.tsx", "{cell}");
        assert!(overlay["source"][0]["line"].as_u64() > Some(0), "{cell}");
        found.push(string(&cell["path"]));
    }
    let found = sorted(found);
    assert_eq!(
        found,
        [
            "/#overlay:delete-project",
            "/#overlay:filters",
            "/#overlay:invite-teammates"
        ]
    );
    let discovery = &report["overlayDiscovery"];
    assert_eq!(
        *discovery,
        json!({"method":"compiler","declared":3,"rendered":3,"captured":3})
    );
    Ok(json!({"ok":true,"overlays":found,"overlayDiscovery":discovery}))
}
