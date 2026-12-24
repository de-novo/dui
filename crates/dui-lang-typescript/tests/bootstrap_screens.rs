use dui_lang_typescript::extract;
use std::{
    fs,
    path::{Path, PathBuf},
};

fn write(root: &Path, name: &str, contents: &str) {
    let path = root.join(name);
    fs::create_dir_all(path.parent().expect("parent")).expect("directory");
    fs::write(path, contents).expect("source");
}

fn model(root: &Path, entry: &str) -> dui_core::source_model::SourceModel {
    extract(root, Path::new(entry)).expect("extract")
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

#[test]
fn typed_api_fixture_discovers_mounted_shelf_screen() {
    let fixture = workspace_root().join("fixtures/typed-api");
    let model = model(&fixture, "main.tsx");
    assert_eq!(model.screens.len(), 1, "screens: {:?}", model.screens);
    assert_eq!(model.screens[0].name, "Shelf");
    assert_eq!(model.screens[0].component, "main.tsx#Shelf");
    assert!(
        model.components.iter().any(|c| c.id == "main.tsx#Shelf"),
        "components: {:?}",
        model.components.iter().map(|c| &c.id).collect::<Vec<_>>()
    );
}

#[test]
fn vite_style_bootstrap_discovers_imported_app_inside_strict_mode_and_providers() {
    let root = tempfile::tempdir().expect("tempdir");
    write(
        root.path(),
        "src/App.tsx",
        r#"export default function App() {
  return <main><h1>Vite App</h1></main>;
}"#,
    );
    write(
        root.path(),
        "src/ThemeProvider.tsx",
        r#"export function ThemeProvider({ children }: { children: React.ReactNode }) {
  return <div className="theme">{children}</div>;
}"#,
    );
    write(
        root.path(),
        "src/main.tsx",
        r#"import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { Provider } from "external-store";
import App from "./App.tsx";
import { ThemeProvider } from "./ThemeProvider.tsx";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Provider store={store}>
      <ThemeProvider>
        <App />
      </ThemeProvider>
    </Provider>
  </StrictMode>,
);
"#,
    );

    let model = model(root.path(), "src/main.tsx");
    assert_eq!(model.screens.len(), 1, "screens: {:?}", model.screens);
    assert_eq!(model.screens[0].name, "App");
    assert_eq!(model.screens[0].component, "src/App.tsx#App");
    assert!(model.screens[0].layout_chain.is_empty());
}

#[test]
fn reexported_and_hoc_wrapped_root_components_are_discovered() {
    // 1. Barrel re-export chain (`src/main.tsx` -> `src/barrel.ts` -> `src/Root.tsx`).
    let reexport = tempfile::tempdir().expect("tempdir");
    write(
        reexport.path(),
        "src/Root.tsx",
        "export function Dashboard() { return <main>Dashboard</main>; }",
    );
    write(
        reexport.path(),
        "src/barrel.ts",
        "export { Dashboard as default } from './Root';",
    );
    write(
        reexport.path(),
        "src/main.tsx",
        r#"import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./barrel";

const container = document.getElementById("root");
if (container) {
  const root = createRoot(container);
  root.render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}
"#,
    );
    let m1 = model(reexport.path(), "src/main.tsx");
    assert_eq!(m1.screens.len(), 1, "screens: {:?}", m1.screens);
    assert_eq!(m1.screens[0].name, "Dashboard");
    assert_eq!(m1.screens[0].component, "src/Root.tsx#Dashboard");

    // 2. HOC-wrapped imported component (`export default memo(App)`).
    let wrapped = tempfile::tempdir().expect("tempdir");
    write(
        wrapped.path(),
        "src/App.tsx",
        "export default function App() { return <main>Memoized</main>; }",
    );
    write(
        wrapped.path(),
        "src/WrappedApp.tsx",
        r#"import { memo } from "react";
import App from "./App";
export default memo(App);
"#,
    );
    write(
        wrapped.path(),
        "src/main.tsx",
        r#"import { hydrateRoot } from "react-dom/client";
import WrappedApp from "./WrappedApp";

hydrateRoot(document.getElementById("root")!, <WrappedApp />);
"#,
    );
    let m2 = model(wrapped.path(), "src/main.tsx");
    assert_eq!(m2.screens.len(), 1, "screens: {:?}", m2.screens);
    assert_eq!(m2.screens[0].name, "App");
    assert_eq!(m2.screens[0].component, "src/App.tsx#App");

    // 3. Classic `ReactDOM.render` with local JSX constant and helper component in entry.
    let classic = tempfile::tempdir().expect("tempdir");
    write(
        classic.path(),
        "src/App.tsx",
        "export function App() { return <main>Classic</main>; }",
    );
    write(
        classic.path(),
        "src/main.tsx",
        r#"import ReactDOM from "react-dom";
import { StrictMode } from "react";
import { App } from "./App";

function LocalErrorBanner() {
  return <p>Error</p>;
}

const tree = (
  <StrictMode>
    <App />
  </StrictMode>
);
ReactDOM.render(tree, document.getElementById("root"));
"#,
    );
    let m3 = model(classic.path(), "src/main.tsx");
    assert_eq!(m3.screens.len(), 1, "screens: {:?}", m3.screens);
    assert_eq!(m3.screens[0].name, "App");
    assert_eq!(m3.screens[0].component, "src/App.tsx#App");
}

#[test]
fn dynamic_ambiguous_uninvoked_and_then_mounts_stay_unknown_without_inventing_screens() {
    let cases = [
        (
            "dynamic call target",
            r#"import { createRoot } from "react-dom/client";
import App from "./App";
function LocalHelper() { return <aside>Helper</aside>; }
declare function chooseRoot(): JSX.Element;
createRoot(document.getElementById("root")!).render(chooseRoot());
"#,
            true,
        ),
        (
            "dynamic ternary target",
            r#"import { createRoot } from "react-dom/client";
import App from "./App";
import Other from "./Other";
declare const isAdmin: boolean;
createRoot(document.getElementById("root")!).render(isAdmin ? <App /> : <Other />);
"#,
            true,
        ),
        (
            "dynamic expression child inside wrapper",
            r#"import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
declare function pickView(): JSX.Element;
createRoot(document.getElementById("root")!).render(<StrictMode>{pickView()}</StrictMode>);
"#,
            true,
        ),
        (
            "ambiguous sibling root components",
            r#"import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import Other from "./Other";
createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
    <Other />
  </StrictMode>,
);
"#,
            true,
        ),
        (
            "external-only unknown root component",
            r#"import { createRoot } from "react-dom/client";
import { ExternalShell } from "external-ui";
createRoot(document.getElementById("root")!).render(<ExternalShell />);
"#,
            true,
        ),
        (
            "uninvoked mount helper",
            r#"import { createRoot } from "react-dom/client";
import App from "./App";
export function mount(el: HTMLElement) {
  createRoot(el).render(<App />);
}
"#,
            false,
        ),
        (
            "async then dynamic import chain is not statically traced",
            r#"import { createRoot } from "react-dom/client";
import("./App").then(({ default: App }) => {
  createRoot(document.getElementById("root")!).render(<App />);
});
"#,
            false,
        ),
    ];

    for (label, main_source, expect_diagnostic) in cases {
        let root = tempfile::tempdir().expect("tempdir");
        write(
            root.path(),
            "src/App.tsx",
            "export default function App() { return <main>App</main>; }",
        );
        write(
            root.path(),
            "src/Other.tsx",
            "export default function Other() { return <main>Other</main>; }",
        );
        write(root.path(), "src/main.tsx", main_source);

        let model = model(root.path(), "src/main.tsx");
        assert!(
            model.screens.is_empty(),
            "{label}: expected 0 screens, got {:?}",
            model.screens
        );
        if expect_diagnostic {
            assert!(
                model
                    .diagnostics
                    .iter()
                    .any(|d| d.code == "unresolved-bootstrap-mount"),
                "{label}: expected unresolved-bootstrap-mount diagnostic, got {:?}",
                model.diagnostics
            );
        }
    }
}
