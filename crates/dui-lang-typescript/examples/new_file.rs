use dui_lang_typescript::{
    ParseCache, extract_incremental_watched_with_oracle_and_defaults as run,
};
use std::{fs, path::Path, time::Instant};
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let root = Path::new(&args[1]);
    let out = Path::new(&args[2]);
    let mut cache = ParseCache::default();
    let mut go = |name: &str, changed: bool| {
        let t = Instant::now();
        let (model, _, _) = run(
            root,
            Path::new("src/main.tsx"),
            &mut cache,
            changed,
            None,
            &[],
            false,
        )
        .expect(name);
        println!("{name} {} ms", t.elapsed().as_millis());
        fs::write(
            out.join(format!("{name}.json")),
            serde_json::to_vec(&model).unwrap(),
        )
        .unwrap();
    };
    go("first", true);
    let page = root.join("src/routes/_authenticated/omega/index.tsx");
    let tree = root.join("src/routeTree.gen.ts");
    let before = fs::read_to_string(&tree).unwrap();
    fs::create_dir_all(page.parent().unwrap()).unwrap();
    fs::write(&page, "import { createFileRoute } from '@tanstack/react-router'\nimport { Bell } from 'lucide-react'\nexport const Route = createFileRoute('/_authenticated/omega/')({ component: Omega })\nfunction Omega() { return <main><Bell /><h1>Omega</h1></main> }\n").unwrap();
    let after = before.replacen("\nconst ", "\nimport { Route as OmegaImport } from './routes/_authenticated/omega/index'\nconst OmegaRoute = OmegaImport.update({ id: '/omega/', path: '/omega', getParentRoute: () => AuthenticatedRouteRoute } as any)\nconst ", 1);
    assert_ne!(before, after);
    fs::write(&tree, after).unwrap();
    for name in ["added", "again"] {
        go(name, true);
    }
    fs::remove_file(&page).unwrap();
    fs::write(&tree, before).unwrap();
    go("removed", true);
}
