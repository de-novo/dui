mod composition;
mod conditions;
mod fonts;
mod lookups;
mod props;
mod stores;
mod stylesheets;

use std::fs;

fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("style.css"),
        r#"section { --c:#921c36; --p:12px; }
em { --c:#16745c; --p:6px; }
.box { color: #333333; padding: 4px; }
.box.on { color: #921c36; padding: 12px; }
strong, em { color: var(--c); padding: var(--p); }
@media(min-width:700px) { .box { padding: 16px; } }
"#,
    )
    .expect("stylesheet");
    fs::write(
        dir.path().join("App.tsx"),
        r#"import "./style.css";
const flag = true;
const items = ["A", "B"];
const n = 7;
const labelProps = { label: "Spread" };
function Label({ label = "Default" }: { label?: string }) { return <strong>{label}</strong>; }
function Frame({ children }: { children?: any }) { return <article>{children}</article>; }
export default function App() {
  return <section className={"box " + (flag ? "on" : "")}>
    Count: {n} items
    {flag && <em>On</em>}
    {items.map((item) => <span key={item}>{item}</span>)}
    <Label {...labelProps} label="Override" />
    <Frame><strong>A</strong></Frame>
  </section>;
}
"#,
    )
    .expect("entry");
    dir
}

#[test]
fn watched_entries_match_cold_after_local_shared_and_style_edits() {
    use dui_lang_typescript::{
        ParseCache, WatchedEntries, extract_entries, extract_entries_watched,
    };
    let dir = project();
    let root = dir.path();
    let entries = ["App.tsx".into(), "Other.tsx".into()];
    fs::write(
        root.join("Other.tsx"),
        "export default function Other(){return <p>One</p>}",
    )
    .expect("second root");
    let mut cache = ParseCache::default();
    let mut previous = WatchedEntries::default();
    extract_entries_watched(root, &entries, &mut cache, true, &mut previous, &[]).expect("seed");
    for (file, content) in [
        (
            "Other.tsx",
            "import './style.css'; export default function Other(){return <p>Two</p>}",
        ),
        ("style.css", "p { color: red }"),
        (
            "App.tsx",
            "export default function App(){return <b>Three</b>}",
        ),
    ] {
        fs::write(root.join(file), content).expect("save");
        let (warm, _) = extract_entries_watched(
            root,
            &entries,
            &mut cache,
            false,
            &mut previous,
            &[file.into()],
        )
        .expect("update");
        assert_eq!(
            warm,
            extract_entries(root, &entries).expect("cold"),
            "{file}"
        );
    }
}
