//! A JSON file has one entry in the model, however the source imports it (#2896).

use super::{node_and_ts7_available, start_oracle, temp_project_in_workspace, write_file};
use dui_core::source_model as m;
use dui_lang_typescript::extract_with_oracle;
use std::path::Path;

const STATIC: &str = "import en from '@/en.json';\nexport const text = en.hello;\n";
const DYNAMIC: &str = "export const load = () => import('./en.json');\n";
const REEXPORT: &str = "export { default as en } from './en.json';\n";
const TEMPLATE: &str = "export const load = (name: string) => import(`./${name}.json`);\n";
const NONE: &str = "export const other = 1;\n";

fn json_hashes(root: &Path) -> Vec<String> {
    let mut oracle = start_oracle(root);
    let model = extract_with_oracle(root, Path::new("src/App.tsx"), Some(oracle.as_mut()))
        .expect("extract with compiler");
    m::validate(&model).expect("valid source model");
    model
        .files
        .into_iter()
        .filter(|file| file.path == "src/en.json")
        .map(|file| {
            assert_eq!(file.language, m::Language::Json);
            file.sha256
        })
        .collect()
}

#[test]
fn a_json_file_is_one_file_however_it_is_imported() {
    let Some(workspace) = node_and_ts7_available() else {
        return;
    };
    for (first, second, entries) in [
        (STATIC, DYNAMIC, 1),
        (STATIC, REEXPORT, 1),
        (STATIC, STATIC, 1),
        (DYNAMIC, NONE, 1),
        (TEMPLATE, NONE, 0),
    ] {
        let project = temp_project_in_workspace(&workspace);
        let root = project.path();
        write_file(
            root,
            "tsconfig.json",
            r#"{
  "compilerOptions": {
    "target": "ES2022",
    "module": "ESNext",
    "moduleResolution": "Bundler",
    "jsx": "react-jsx",
    "resolveJsonModule": true,
    "paths": { "@/*": ["./src/*"] },
    "noEmit": true
  },
  "include": ["src"]
}"#,
        );
        write_file(root, "src/first.ts", first);
        write_file(root, "src/second.ts", second);
        write_file(
            root,
            "src/App.tsx",
            "import './first';\nimport './second';\nexport default function App() { return <p>Home</p>; }\n",
        );
        write_file(root, "src/en.json", r#"{"hello":"Hello"}"#);
        let before = json_hashes(root);
        assert_eq!(before.len(), entries, "{first}{second}");
        write_file(root, "src/en.json", r#"{"hello":"Good evening"}"#);
        let after = json_hashes(root);
        assert_eq!(after.len(), entries, "{first}{second}");
        assert_eq!(before == after, entries == 0, "{first}{second}");
    }
}
