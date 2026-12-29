//! Read Radix controls through the project's compiler, then map a Next.js App Router project
//! and state which routes only its server can render.
use super::{
    Case, PathBuf, Result, Value, array, env, find, fs, hosts, json, link, mobile, path, read,
    string,
};

const JSX: &str = "declare namespace JSX { interface IntrinsicElements { [elem: string]: any; } }
export function useState<T>(initial: T): [T, (v: T) => void];";
const DIALOG: &str =
    "export interface DialogProps { open?: boolean; defaultOpen?: boolean; children?: any; }
export function Root(props: DialogProps): any;
export const Dialog = Root;";
const TABS: &str = "export interface TabsProps<V extends string = string> { value?: V; defaultValue?: V; children?: any; }
export function Root<V extends string = string>(props: TabsProps<V>): any;";

pub(super) fn page(request: &hosts::Request) -> hosts::Page {
    hosts::Page::html(
        200,
        if request.path == "/pricing" {
            "<html><body><main><h1>Client Pricing</h1><a href='/'>Home</a></main></body></html>"
        } else {
            "<html><body><main><h1>Next Server Home</h1><a href='/pricing'>Pricing</a></main></body></html>"
        },
    )
}

pub(super) fn check(c: &Case) -> Result<Value> {
    let controls = radix(c)?;
    let mut summary = app_router(c)?;
    summary["radixControlsFound"] = json!(controls);
    Ok(summary)
}

fn radix(c: &Case) -> Result<usize> {
    let project = c.dir.path().join("radix-app");
    let modules = project.join("node_modules");
    fs::create_dir_all(project.join("src"))?;
    for (name, version, types) in [
        ("react", "19.2.0", JSX),
        ("@radix-ui/react-dialog", "1.1.0", DIALOG),
        ("@radix-ui/react-tabs", "1.1.0", TABS),
    ] {
        let package = modules.join(name);
        fs::create_dir_all(&package)?;
        fs::write(
            package.join("package.json"),
            json!({"name":name,"version":version,"types":"index.d.ts"}).to_string(),
        )?;
        fs::write(package.join("index.d.ts"), types)?;
    }
    link(
        &env::current_dir()?.join("node_modules/typescript"),
        &modules.join("typescript"),
    )?;
    let write = |name: &str, value: Value| fs::write(project.join(name), value.to_string());
    write(
        "package.json",
        json!({"name":"radix-fixture","private":true}),
    )?;
    write(
        "tsconfig.json",
        json!({
            "compilerOptions": {
                "target": "ES2022",
                "module": "ESNext",
                "moduleResolution": "bundler",
                "jsx": "react-jsx",
                "strict": true,
                "noEmit": true,
            },
            "include": ["src"],
        }),
    )?;
    write(
        "dui.json",
        json!({"tsconfig":"tsconfig.json","path":"/","widths":[375],"readySelector":"body"}),
    )?;
    fs::write(
        project.join("src/SettingsModal.tsx"),
        include_str!("next/SettingsModal.tsx"),
    )?;
    let scan = c.run(&["scan", path(&project), path(&project.join("dui.json"))])?;
    for name in ["@radix-ui/react-dialog", "@radix-ui/react-tabs"] {
        assert_eq!(scan["versions"][name], "1.1.0", "{name}");
    }
    let facts = array(&scan["facts"]).iter();
    let controls: Vec<_> = facts.filter(|fact| fact["kind"] == "control").collect();
    // The first control of a package has this field with one of these shapes.
    let field = |package: &str, name: &str, kind: Option<&str>, shapes: &[&str]| -> Result {
        let fact = controls.iter().find(|fact| fact["package"] == package);
        let fact = fact.ok_or_else(|| format!("missing {package}: {}", scan["facts"]))?;
        ensure!(
            fact["fields"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|field| {
                    field["name"] == name
                        && kind.is_none_or(|kind| field["type"] == kind)
                        && shapes.iter().any(|shape| field["shape"]["kind"] == *shape)
                }),
            "missing {name}: {fact}"
        );
        Ok(())
    };
    field(
        "@radix-ui/react-dialog",
        "open",
        Some("boolean"),
        &["boolean", "union"],
    )?;
    field("@radix-ui/react-tabs", "value", None, &["union"])?;
    Ok(controls.len())
}

fn app_router(c: &Case) -> Result<Value> {
    let app = c.dir.path().join("next-app");
    for (dir, page) in [
        (
            "app",
            "export default async function HomePage() {\n  return <main><h1>Next Server Home</h1></main>;\n}\n",
        ),
        (
            "app/(marketing)/pricing",
            "\"use client\";\nexport default function PricingPage() {\n  return <main><h1>Client Pricing</h1></main>;\n}\n",
        ),
        (
            "app/orders/[id]",
            "export default async function OrderDetail() {\n  return <main><h1>Order</h1></main>;\n}\n",
        ),
    ] {
        let dir = app.join(dir);
        fs::create_dir_all(&dir)?;
        fs::write(dir.join("page.tsx"), page)?;
    }
    let manifest = |name: &str, value: Value| -> Result<PathBuf> {
        let file = app.join(name);
        fs::write(&file, value.to_string())?;
        Ok(file)
    };
    let served = manifest(
        "dui.json",
        json!({"host":"next","command":hosts::command(&["next"])?,"widths":[375,1280]}),
    )?;
    let out = c.dir.path().join("out-next");
    c.run(&["run", path(&app), path(&served), path(&out)])?;
    let report = read(out.join("report.json"))?;
    let verified = &report["coverage"]["verified"];
    assert_eq!(*verified, 4, "/ and /pricing at two widths");
    let routes = &report["nextAppRoutes"];
    assert_eq!(array(routes).len(), 3, "/, /pricing and /orders/:id");
    let boundaries = array(&report["serverComponentBoundaries"]);
    assert!(
        boundaries.iter().any(|route| route["path"] == "/"
            && route["isClientComponent"] == false
            && string(&route["boundaryNote"]).contains("server-component")),
        "{boundaries:?}"
    );
    assert_eq!(find(routes, "path", "/pricing")["isClientComponent"], true);

    // Without a URL, a command or the `next` program there is nothing to capture.
    let missing = manifest("dui-missing.json", json!({"host":"next","widths":[375]}))?;
    let out = c.dir.path().join("out-missing");
    let reason = mobile::unrenderable(
        c,
        &[("DUI_NEXT_BIN", "/nonexistent/next")],
        &["run", path(&app), path(&missing), path(&out)],
        "nextjs-web",
        "no-next-binary",
    )?;
    Ok(json!({
        "status": "ok",
        "nextVerifiedCells": verified,
        "nextAppRoutes": array(routes).len(),
        "serverComponentBoundaries": boundaries.len(),
        "missingNextReason": reason,
    }))
}
