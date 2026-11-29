use dui_core::source_model as m;
use dui_lang_typescript::{ParseCache, extract, extract_incremental};
use std::{fs, path::Path};

fn write(root: &Path, path: &str, text: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().expect("parent")).expect("mkdir");
    fs::write(file, text).expect("write");
}

fn assert_rejected(root: &Path, entry: &str, label: &str) {
    let model = extract(root, Path::new(entry)).expect("extract");
    m::validate(&model).expect("valid model");
    assert!(
        model.screens.is_empty(),
        "{label}: expected 0 screens, got {:#?}",
        model.screens
    );
}

#[test]
fn typed_api_fixture_discovers_shelf_screen_from_async_bootstrap() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/typed-api");
    let model = extract(&fixture, Path::new("main.tsx")).expect("extract typed-api");
    m::validate(&model).expect("valid model");
    assert_eq!(
        model.screens.len(),
        1,
        "expected 1 screen for fixtures/typed-api (got {} screens, {} components)",
        model.screens.len(),
        model.components.len(),
    );
    let screen = &model.screens[0];
    assert_eq!(screen.name, "Shelf");
    assert_eq!(screen.id, "main.tsx#loadShelf");
    assert_eq!(screen.component, "main.tsx#loadShelf");
    assert_eq!(screen.route, None);
    assert_eq!(screen.location.file, "main.tsx");
    let component = model
        .component(&screen.component)
        .expect("screen component must exist in model.components");
    assert!(
        component.slots.iter().any(|slot| slot.name == "shelf"),
        "expected shelf slot on mounted bootstrap component: {:#?}",
        component.slots
    );
    let m::Node::Element(main) = &component.root else {
        panic!("expected <main> root element, got {:#?}", component.root);
    };
    assert_eq!(main.tag, "main");
    assert_eq!(
        main.props.get("aria-label"),
        Some(&m::Expr::Literal {
            value: serde_json::json!("Shelf"),
        })
    );
    let list = main
        .children
        .iter()
        .find_map(|node| match node {
            m::Node::List(list) => Some(list),
            _ => None,
        })
        .expect("shelf.books.map list inside <main>");
    assert_eq!(
        list.source,
        m::Expr::Slot {
            slot: "main.tsx#loadShelf.shelf".into(),
            path: vec!["books".into()],
        }
    );
    assert!(matches!(list.key, Some(m::Expr::Item { .. })));
}

#[test]
fn vite_starter_discovers_imported_app_inside_strict_mode() {
    let project = tempfile::tempdir().expect("tempdir");
    let root = project.path();
    write(
        root,
        "src/App.tsx",
        r#"import { useState } from "react";

export default function App() {
  const [count, setCount] = useState(0);
  return (
    <main>
      <h1>Vite + React</h1>
      <button onClick={() => setCount((c) => c + 1)}>count is {count}</button>
    </main>
  );
}
"#,
    );
    write(
        root,
        "src/main.tsx",
        r#"import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App.tsx";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
"#,
    );
    let model = extract(root, Path::new("src/main.tsx")).expect("extract vite starter");
    m::validate(&model).expect("valid model");
    assert_eq!(
        model.screens.len(),
        1,
        "expected 1 screen for Vite starter (got {} screens, {} components)",
        model.screens.len(),
        model.components.len(),
    );
    let screen = &model.screens[0];
    assert_eq!(screen.name, "App");
    assert_eq!(screen.component, "src/App.tsx#App");
    assert_eq!(screen.id, "src/App.tsx#App");
    assert_eq!(screen.route, None);
    assert_eq!(screen.location.file, "src/main.tsx");
}

#[test]
fn existing_fixtures_keep_expected_screens_with_bootstrap_tracing() {
    let fixtures_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    for (dir, entry, expected_component) in [
        ("toggle", "main.tsx", "main.tsx#Catalog"),
        ("replay", "main.tsx", "main.tsx#Example"),
        ("ui-sdk-primitives", "main.tsx", "main.tsx#Fixture"),
    ] {
        let model = extract(&fixtures_root.join(dir), Path::new(entry)).expect(dir);
        m::validate(&model).expect(dir);
        assert_eq!(model.screens.len(), 1, "{dir}: {:#?}", model.screens);
        assert_eq!(model.screens[0].component, expected_component, "{dir}");
    }
    let source_model = extract(
        &fixtures_root.join("source-model"),
        Path::new("src/App.tsx"),
    )
    .expect("source-model");
    m::validate(&source_model).expect("valid source-model");
    let routes: Vec<_> = source_model
        .screens
        .iter()
        .filter_map(|s| s.route.as_deref())
        .collect();
    assert_eq!(routes, ["/", "/settings"]);
}

#[test]
fn async_bootstrap_variants_and_root_bindings_discover_screens() {
    // 1. Bound ReactDOM.createRoot + async function + container null throw guard + .catch(console.error)
    {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write(
            root,
            "src/App.tsx",
            "export default function App() { return <main>App</main>; }\n",
        );
        write(
            root,
            "src/main.tsx",
            r#"import * as React from "react";
import * as ReactDOM from "react-dom/client";
import App from "./App";

const container = document.getElementById("root");
if (!container) throw new Error("missing root");
const appRoot = ReactDOM.createRoot(container);

async function start() {
  await fetch("/api/config");
  appRoot.render(
    <React.StrictMode>
      <App />
    </React.StrictMode>,
  );
}
start().catch(console.error);
"#,
        );
        let model = extract(root, Path::new("src/main.tsx")).expect("extract");
        m::validate(&model).expect("valid");
        assert_eq!(model.screens.len(), 1);
        assert_eq!(model.screens[0].component, "src/App.tsx#App");
    }

    // 2. Positive container guard `if (container) { createRoot(container).render(...); }`
    {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write(
            root,
            "src/App.tsx",
            "export function App() { return <main>Guarded</main>; }\n",
        );
        write(
            root,
            "src/main.tsx",
            r##"import { createRoot } from "react-dom/client";
import { App } from "./App";

const container = document.querySelector("#root");
if (container) {
  createRoot(container).render(<App />);
}
"##,
        );
        let model = extract(root, Path::new("src/main.tsx")).expect("extract");
        m::validate(&model).expect("valid");
        assert_eq!(model.screens.len(), 1);
        assert_eq!(model.screens[0].component, "src/App.tsx#App");
    }

    // 3. Async IIFE mounting inline JSX + root plumbing excluded from slots
    {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write(
            root,
            "src/main.tsx",
            r#"import { createRoot } from "react-dom/client";

void (async () => {
  const feed = await fetch("/api/feed").then((r) => r.json());
  const tree = (
    <main aria-label="Feed">
      {feed.items.map((item: { id: string; title: string }) => (
        <p key={item.id}>{item.title}</p>
      ))}
    </main>
  );
  const el = document.getElementById("app")!;
  const root = createRoot(el);
  root.render(tree);
})();
"#,
        );
        let model = extract(root, Path::new("src/main.tsx")).expect("extract");
        m::validate(&model).expect("valid");
        assert_eq!(model.screens.len(), 1);
        assert_eq!(model.screens[0].name, "Feed");
        let comp = model
            .component(&model.screens[0].component)
            .expect("inline component");
        assert!(comp.slots.iter().any(|s| s.name == "feed"));
        assert!(
            comp.slots
                .iter()
                .all(|s| s.name != "root" && s.name != "el"),
            "mount plumbing must not leak into slots: {:#?}",
            comp.slots
        );
    }

    // 4. Invoked promise `.then(...)` bootstrap mounting inline JSX using callback param
    {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write(
            root,
            "src/main.tsx",
            r#"import { createRoot } from "react-dom/client";

async function fetchShelf() {
  const res = await fetch("/api/shelf");
  return res.json();
}

fetchShelf().then((shelf) => {
  createRoot(document.getElementById("app")!).render(
    <main aria-label="PromiseShelf">
      {shelf.books.map((book: { id: string; title: string }) => (
        <article key={book.id}>{book.title}</article>
      ))}
    </main>,
  );
});
"#,
        );
        let model = extract(root, Path::new("src/main.tsx")).expect("extract");
        m::validate(&model).expect("valid");
        assert_eq!(model.screens.len(), 1);
        assert_eq!(model.screens[0].name, "PromiseShelf");
        let comp = model
            .component(&model.screens[0].component)
            .expect("component");
        assert!(comp.slots.iter().any(|s| s.name == "shelf"));
    }

    // 5. hydrateRoot + React.createElement + flushSync + imported helper module
    {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write(
            root,
            "src/App.tsx",
            "export default function App() { return <main>Hydrated</main>; }\n",
        );
        write(
            root,
            "src/boot.tsx",
            r#"import React, { StrictMode } from "react";
import { hydrateRoot } from "react-dom/client";
import App from "./App";

export async function boot() {
  hydrateRoot(
    document.getElementById("root")!,
    React.createElement(StrictMode, null, React.createElement(App)),
  );
}
"#,
        );
        write(
            root,
            "src/main.tsx",
            r#"import { boot } from "./boot";
void boot();
"#,
        );
        let model = extract(root, Path::new("src/main.tsx")).expect("extract");
        m::validate(&model).expect("valid");
        assert_eq!(model.screens.len(), 1);
        assert_eq!(model.screens[0].component, "src/App.tsx#App");
    }

    // 6. flushSync wrapper around createRoot
    {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write(
            root,
            "src/App.tsx",
            "export function App() { return <main>Sync</main>; }\n",
        );
        write(
            root,
            "src/main.tsx",
            r##"import { createRoot } from "react-dom/client";
import { flushSync } from "react-dom";
import { App } from "./App";

flushSync(() => createRoot(document.querySelector("#app")!).render(<App />));
"##,
        );
        let model = extract(root, Path::new("src/main.tsx")).expect("extract");
        m::validate(&model).expect("valid");
        assert_eq!(model.screens.len(), 1);
        assert_eq!(model.screens[0].component, "src/App.tsx#App");
    }
}

#[test]
fn follows_local_imported_bindings_reexports_and_supported_transparent_wrappers() {
    // 1. Barrel re-export + tsconfig path alias + memo + nested StrictMode/Suspense/Fragment/Context
    {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write(
            root,
            "tsconfig.json",
            r#"{"compilerOptions":{"baseUrl":".","paths":{"@/*":["./src/*"]}}}"#,
        );
        write(
            root,
            "src/context.ts",
            r#"import { createContext } from "react";
export const ThemeContext = createContext("light");
"#,
        );
        write(
            root,
            "src/App.tsx",
            r#"import { memo } from "react";
function Dashboard() {
  return <main>Dashboard</main>;
}
export default memo(Dashboard);
"#,
        );
        write(
            root,
            "src/views/index.ts",
            r#"export { default as MainDashboard } from "@/App";
"#,
        );
        write(
            root,
            "src/main.tsx",
            r#"import { Fragment, Profiler, StrictMode as SM, Suspense, memo } from "react";
import { createRoot as makeRoot } from "react-dom/client";
import { ThemeContext } from "@/context";
import { MainDashboard as Aliased } from "@/views";

const RootView = memo(Aliased);

makeRoot(document.getElementById("root")!).render(
  <SM>
    <Profiler id="root" onRender={() => {}}>
      <Suspense fallback={<p>Loading</p>}>
        <ThemeContext.Provider value="dark">
          <ThemeContext value="dark">
            <Fragment>
              <>
                <RootView />
              </>
            </Fragment>
          </ThemeContext>
        </ThemeContext.Provider>
      </Suspense>
    </Profiler>
  </SM>,
);
"#,
        );
        let model = extract(root, Path::new("src/main.tsx")).expect("extract");
        m::validate(&model).expect("valid");
        assert_eq!(
            model.screens.len(),
            1,
            "screens: {:#?}, diagnostics: {:#?}, components: {:#?}",
            model.screens,
            model.diagnostics,
            model.components.iter().map(|c| &c.id).collect::<Vec<_>>()
        );
        assert_eq!(model.screens[0].component, "src/App.tsx#Dashboard");
        assert_eq!(model.screens[0].name, "Dashboard");
    }

    // 2. Namespace import (`import * as Views from "./App"`) + React.lazy inside Suspense
    {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write(
            root,
            "src/App.tsx",
            "export function Home() { return <main>Home</main>; }\n",
        );
        write(
            root,
            "src/main.tsx",
            r#"import { Suspense, lazy } from "react";
import { createRoot } from "react-dom/client";

const LazyHome = lazy(() => import("./App").then((m) => ({ default: m.Home })));

createRoot(document.getElementById("root")!).render(
  <Suspense fallback={null}>
    <LazyHome />
  </Suspense>,
);
"#,
        );
        let model = extract(root, Path::new("src/main.tsx")).expect("extract");
        m::validate(&model).expect("valid");
        assert_eq!(model.screens.len(), 1);
        assert_eq!(model.screens[0].component, "src/App.tsx#Home");
    }

    // 3. Namespace import `<Views.Home />`
    {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write(
            root,
            "src/App.tsx",
            "export function Home() { return <main>Home</main>; }\n",
        );
        write(
            root,
            "src/main.tsx",
            r#"import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import * as Views from "./App";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Views.Home />
  </StrictMode>,
);
"#,
        );
        let model = extract(root, Path::new("src/main.tsx")).expect("extract");
        m::validate(&model).expect("valid");
        assert_eq!(model.screens.len(), 1);
        assert_eq!(model.screens[0].component, "src/App.tsx#Home");
    }

    // 4. Local modeled layout component wrapping imported App preserves both
    {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write(
            root,
            "src/Layout.tsx",
            "export function Layout({ children }: { children?: any }) { return <div className=\"shell\">{children}</div>; }\n",
        );
        write(
            root,
            "src/App.tsx",
            "export default function App() { return <main>Inside layout</main>; }\n",
        );
        write(
            root,
            "src/main.tsx",
            r#"import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { Layout } from "./Layout";
import App from "./App";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Layout>
      <App />
    </Layout>
  </StrictMode>,
);
"#,
        );
        let model = extract(root, Path::new("src/main.tsx")).expect("extract");
        m::validate(&model).expect("valid");
        assert_eq!(model.screens.len(), 1);
        let root_comp = model
            .component(&model.screens[0].component)
            .expect("mounted root component");
        let m::Node::Instance(layout_inst) = &root_comp.root else {
            panic!("expected Layout instance, got {:#?}", root_comp.root);
        };
        assert_eq!(layout_inst.component, "src/Layout.tsx#Layout");
        assert!(
            matches!(
                layout_inst.children.first(),
                Some(m::Node::Instance(app_inst)) if app_inst.component == "src/App.tsx#App"
            ),
            "expected App instance inside Layout children: {:#?}",
            layout_inst.children
        );
    }
}

#[test]
fn router_screens_take_precedence_over_bootstrap_root_wrapper() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    write(
        root,
        "src/Home.tsx",
        "export function Home() { return <main>Home</main>; }\n",
    );
    write(
        root,
        "src/Settings.tsx",
        "export function Settings() { return <main>Settings</main>; }\n",
    );
    write(
        root,
        "src/App.tsx",
        r#"import { BrowserRouter, Route, Routes } from "react-router";
import { Home } from "./Home";
import { Settings } from "./Settings";

export default function App() {
  return (
    <BrowserRouter>
      <Routes>
        <Route path="/" element={<Home />} />
        <Route path="/settings" element={<Settings />} />
      </Routes>
    </BrowserRouter>
  );
}
"#,
    );
    write(
        root,
        "src/main.tsx",
        r#"import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
"#,
    );
    let model = extract(root, Path::new("src/main.tsx")).expect("extract");
    m::validate(&model).expect("valid");
    let routes: Vec<_> = model
        .screens
        .iter()
        .filter_map(|s| s.route.as_deref())
        .collect();
    assert_eq!(routes, ["/", "/settings"]);
    assert_eq!(model.screens.len(), 2);
}

#[test]
fn rejects_uninvoked_mounts() {
    let cases = [
        (
            "uninvoked sync function",
            r#"import { createRoot } from "react-dom/client";
import App from "./App";
function mount() {
  createRoot(document.getElementById("root")!).render(<App />);
}
"#,
        ),
        (
            "uninvoked async bootstrap (typed-api without void loadShelf())",
            r#"import { createRoot } from "react-dom/client";
async function loadShelf() {
  const shelf = await fetch("/api/shelf").then((r) => r.json());
  createRoot(document.getElementById("app")!).render(
    <main aria-label="Shelf">{shelf.title}</main>,
  );
}
"#,
        ),
        (
            "exported but uninvoked bootstrap",
            r#"import { createRoot } from "react-dom/client";
import App from "./App";
export function bootstrap() {
  createRoot(document.getElementById("root")!).render(<App />);
}
"#,
        ),
        (
            "void reference without call",
            r#"import { createRoot } from "react-dom/client";
import App from "./App";
async function boot() {
  createRoot(document.getElementById("root")!).render(<App />);
}
void boot;
"#,
        ),
        (
            "event listener callback",
            r#"import { createRoot } from "react-dom/client";
import App from "./App";
window.addEventListener("load", () => {
  createRoot(document.getElementById("root")!).render(<App />);
});
"#,
        ),
        (
            "uninvoked mount does not fall back to private local component",
            r#"import { createRoot } from "react-dom/client";
function PrivateApp() {
  return <main>Private</main>;
}
function mount() {
  createRoot(document.getElementById("root")!).render(<PrivateApp />);
}
"#,
        ),
        (
            "dead false branch",
            r#"import { createRoot } from "react-dom/client";
import App from "./App";
if (false) {
  createRoot(document.getElementById("root")!).render(<App />);
}
"#,
        ),
        (
            "external ambient promise .then",
            r#"import { createRoot } from "react-dom/client";
import App from "./App";
declare const externalReady: Promise<void>;
externalReady.then(() => {
  createRoot(document.getElementById("root")!).render(<App />);
});
"#,
        ),
    ];

    for (label, main_src) in cases {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write(
            root,
            "src/App.tsx",
            "export default function App() { return <main>App</main>; }\n",
        );
        write(root, "src/main.tsx", main_src);
        assert_rejected(root, "src/main.tsx", label);
    }
}

#[test]
fn rejects_ambiguous_conditional_and_multiple_mounts() {
    let cases = [
        (
            "two createRoot mounts",
            r#"import { createRoot } from "react-dom/client";
import A from "./A";
import B from "./B";
createRoot(document.getElementById("a")!).render(<A />);
createRoot(document.getElementById("b")!).render(<B />);
"#,
        ),
        (
            "same root rendered twice",
            r#"import { createRoot } from "react-dom/client";
import A from "./A";
import B from "./B";
const root = createRoot(document.getElementById("root")!);
root.render(<A />);
root.render(<B />);
"#,
        ),
        (
            "hydrateRoot followed by render",
            r#"import { hydrateRoot } from "react-dom/client";
import A from "./A";
import B from "./B";
const root = hydrateRoot(document.getElementById("root")!, <A />);
root.render(<B />);
"#,
        ),
        (
            "bootstrap helper called twice",
            r#"import { createRoot } from "react-dom/client";
import A from "./A";
function mount() {
  createRoot(document.getElementById("root")!).render(<A />);
}
mount();
mount();
"#,
        ),
        (
            "root unmounted during bootstrap",
            r#"import { createRoot } from "react-dom/client";
import A from "./A";
const root = createRoot(document.getElementById("root")!);
root.render(<A />);
root.unmount();
"#,
        ),
        (
            "runtime conditional mount",
            r#"import { createRoot } from "react-dom/client";
import A from "./A";
declare const enabled: boolean;
if (enabled) {
  createRoot(document.getElementById("root")!).render(<A />);
}
"#,
        ),
        (
            "conditional helper call",
            r#"import { createRoot } from "react-dom/client";
import A from "./A";
declare const enabled: boolean;
function mount() {
  createRoot(document.getElementById("root")!).render(<A />);
}
if (enabled) {
  mount();
}
"#,
        ),
        (
            "if/else mounting different screens",
            r#"import { createRoot } from "react-dom/client";
import A from "./A";
import B from "./B";
declare const isAdmin: boolean;
const root = createRoot(document.getElementById("root")!);
if (isAdmin) {
  root.render(<A />);
} else {
  root.render(<B />);
}
"#,
        ),
        (
            "conditional early return before mount",
            r#"import { createRoot } from "react-dom/client";
import A from "./A";
declare const enabled: boolean;
function boot() {
  if (!enabled) return;
  createRoot(document.getElementById("root")!).render(<A />);
}
boot();
"#,
        ),
        (
            "unrelated container positive guard",
            r#"import { createRoot } from "react-dom/client";
import A from "./A";
const other = document.getElementById("banner");
if (other) {
  createRoot(document.getElementById("root")!).render(<A />);
}
"#,
        ),
        (
            "unrelated container negative guard",
            r#"import { createRoot } from "react-dom/client";
import A from "./A";
function boot() {
  const other = document.getElementById("banner");
  if (!other) return;
  createRoot(document.getElementById("root")!).render(<A />);
}
boot();
"#,
        ),
        (
            "ternary JSX argument",
            r#"import { createRoot } from "react-dom/client";
import A from "./A";
import B from "./B";
declare const flag: boolean;
createRoot(document.getElementById("root")!).render(flag ? <A /> : <B />);
"#,
        ),
        (
            "multiple sibling components inside StrictMode",
            r#"import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import A from "./A";
import B from "./B";
createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <A />
    <B />
  </StrictMode>,
);
"#,
        ),
        (
            "multiple sibling components inside fragment",
            r#"import { createRoot } from "react-dom/client";
import A from "./A";
import B from "./B";
createRoot(document.getElementById("root")!).render(
  <>
    <A />
    <B />
  </>,
);
"#,
        ),
        (
            "empty StrictMode wrapper",
            r#"import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
createRoot(document.getElementById("root")!).render(<StrictMode />);
"#,
        ),
        (
            "try/catch mounting different views",
            r#"import { createRoot } from "react-dom/client";
import A from "./A";
import B from "./B";
const root = createRoot(document.getElementById("root")!);
async function boot() {
  try {
    await fetch("/api/data");
    root.render(<A />);
  } catch {
    root.render(<B />);
  }
}
void boot();
"#,
        ),
        (
            "promise catch mounting fallback view",
            r#"import { createRoot } from "react-dom/client";
import A from "./A";
import B from "./B";
const root = createRoot(document.getElementById("root")!);
fetch("/api/data")
  .then(() => root.render(<A />))
  .catch(() => root.render(<B />));
"#,
        ),
        (
            "recursive bootstrap cycle",
            r#"import { createRoot } from "react-dom/client";
import A from "./A";
function boot() {
  boot();
  createRoot(document.getElementById("root")!).render(<A />);
}
boot();
"#,
        ),
    ];

    for (label, main_src) in cases {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write(
            root,
            "src/A.tsx",
            "export default function A() { return <main>A</main>; }\n",
        );
        write(
            root,
            "src/B.tsx",
            "export default function B() { return <main>B</main>; }\n",
        );
        write(root, "src/main.tsx", main_src);
        assert_rejected(root, "src/main.tsx", label);
    }
}

#[test]
fn rejects_non_react_dom_shadowed_reassigned_and_unsupported_wrappers() {
    let cases = [
        (
            "non-react-dom createRoot import",
            r#"import { createRoot } from "fake-dom";
import App from "./App";
createRoot(document.getElementById("root")!).render(<App />);
"#,
        ),
        (
            "shadowed createRoot parameter",
            r#"import { createRoot } from "react-dom/client";
import App from "./App";
function boot(createRoot: any) {
  createRoot(document.getElementById("root")!).render(<App />);
}
boot(fake);
"#,
        ),
        (
            "reassigned root binding",
            r#"import { createRoot } from "react-dom/client";
import App from "./App";
declare const other: any;
let root = createRoot(document.getElementById("root")!);
root = other;
root.render(<App />);
"#,
        ),
        (
            "conditionally reassigned root binding",
            r#"import { createRoot } from "react-dom/client";
import App from "./App";
declare const flag: boolean;
declare const other: any;
let root = createRoot(document.getElementById("root")!);
if (flag) {
  root = other;
}
root.render(<App />);
"#,
        ),
        (
            "unsupported external library wrapper",
            r#"import { createRoot } from "react-dom/client";
import { UnknownProvider } from "some-ui-lib";
import App from "./App";
createRoot(document.getElementById("root")!).render(
  <UnknownProvider>
    <App />
  </UnknownProvider>,
);
"#,
        ),
        (
            "non-react StrictMode wrapper",
            r#"import { StrictMode } from "not-react";
import { createRoot } from "react-dom/client";
import App from "./App";
createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
"#,
        ),
        (
            "shadowed StrictMode parameter",
            r#"import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
function boot(StrictMode: any) {
  createRoot(document.getElementById("root")!).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}
boot(fake);
"#,
        ),
        (
            "non-react memo HOC",
            r#"import { memo } from "not-react";
import { createRoot } from "react-dom/client";
import App from "./App";
const Wrapped = memo(App);
createRoot(document.getElementById("root")!).render(<Wrapped />);
"#,
        ),
        (
            "non-react createContext provider",
            r#"import { createContext } from "other-lib";
import { createRoot } from "react-dom/client";
import App from "./App";
const Ctx = createContext(null);
createRoot(document.getElementById("root")!).render(
  <Ctx.Provider value={1}>
    <App />
  </Ctx.Provider>,
);
"#,
        ),
        (
            "opaque dynamic mounted expression",
            r#"import { createRoot } from "react-dom/client";
declare function buildElement(): any;
createRoot(document.getElementById("root")!).render(buildElement());
"#,
        ),
        (
            "non-createElement call inside StrictMode",
            r#"import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
declare function wrap(c: any): any;
createRoot(document.getElementById("root")!).render(
  <StrictMode>{wrap(App)}</StrictMode>,
);
"#,
        ),
    ];

    for (label, main_src) in cases {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write(
            root,
            "src/App.tsx",
            "export default function App() { return <main>App</main>; }\n",
        );
        write(root, "src/main.tsx", main_src);
        assert_rejected(root, "src/main.tsx", label);
    }
}

#[test]
fn query_view_bootstrap_falls_through_without_spurious_diagnostic() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    write(
        root,
        "src/ModelView.tsx",
        "export function ModelView() { return <main>Model</main>; }\n",
    );
    write(
        root,
        "src/Viewer.tsx",
        "export function Viewer() { return <main>Viewer</main>; }\n",
    );
    write(
        root,
        "src/preview.tsx",
        r#"import { createRoot } from "react-dom/client";
import { ModelView } from "./ModelView";
import { Viewer } from "./Viewer";

const root = createRoot(document.getElementById("root")!);
if (new URLSearchParams(location.search).get("view") === "model") {
  root.render(<ModelView />);
} else {
  root.render(<Viewer />);
}
"#,
    );
    let model = extract(root, Path::new("src/preview.tsx")).expect("extract");
    m::validate(&model).expect("valid");
    let routes: Vec<_> = model
        .screens
        .iter()
        .filter_map(|s| s.route.as_deref())
        .collect();
    assert_eq!(routes, ["/", "/?view=model"]);
    assert!(
        model
            .diagnostics
            .iter()
            .all(|d| d.code != "unresolved-bootstrap-mount"),
        "query views should not inherit a rejected bootstrap diagnostic: {:#?}",
        model.diagnostics
    );
}

#[test]
fn incremental_cache_matches_cold_extraction_across_bootstrap_edits() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    write(
        root,
        "src/App.tsx",
        "export default function App() { return <main>First</main>; }\n",
    );
    write(
        root,
        "src/Other.tsx",
        "export default function Other() { return <main>Second</main>; }\n",
    );
    write(
        root,
        "src/main.tsx",
        r#"import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
"#,
    );
    let entry = Path::new("src/main.tsx");
    let mut cache = ParseCache::default();
    let (warm1, _) = extract_incremental(root, entry, &mut cache).expect("warm1");
    let cold1 = extract(root, entry).expect("cold1");
    assert_eq!(warm1, cold1);
    assert_eq!(warm1.screens.len(), 1);
    assert_eq!(warm1.screens[0].component, "src/App.tsx#App");

    write(
        root,
        "src/main.tsx",
        r#"import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import Other from "./Other";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Other />
  </StrictMode>,
);
"#,
    );
    let (warm2, _) = extract_incremental(root, entry, &mut cache).expect("warm2");
    let cold2 = extract(root, entry).expect("cold2");
    assert_eq!(warm2, cold2);
    assert_eq!(warm2.screens.len(), 1);
    assert_eq!(warm2.screens[0].component, "src/Other.tsx#Other");

    write(
        root,
        "src/main.tsx",
        r#"import { createRoot } from "react-dom/client";
import Other from "./Other";

function uninvoked() {
  createRoot(document.getElementById("root")!).render(<Other />);
}
"#,
    );
    let (warm3, _) = extract_incremental(root, entry, &mut cache).expect("warm3");
    let cold3 = extract(root, entry).expect("cold3");
    assert_eq!(warm3, cold3);
    assert!(warm3.screens.is_empty());
}
