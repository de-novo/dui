//! The syntax of single texts. The project's compiler reads each one alone, so that it loads and
//! checks nothing else.
use super::{
    host::{self, Enums, Host, Step},
    syntax::{At, Tree},
    *,
};
use dui_lang_typescript::discovery::{DiscoveryOptions, discover_typescript_compiler, loader};
use std::{cell::Cell, path::PathBuf};

/// The kinds of node and the fields that are read from each.
pub(crate) type Fields = &'static [(&'static [&'static str], &'static [&'static str])];

/// The compiler for an app inside `root`, or the reason why none can be used.
pub(crate) fn select(app: &Path, root: &Path) -> Result<Value, String> {
    let options = DiscoveryOptions {
        allow_typescript6: true,
        dependency_roots: &[app, root],
    };
    let found = discover_typescript_compiler(app, options).map_err(|e| e.to_string())?;
    match loader(&found) {
        Value::Null => Err(found["reason"].as_str().unwrap_or_default().to_owned()),
        compiler => Ok(compiler),
    }
}

pub(crate) struct Parser<'h> {
    host: &'h Host,
    dir: PathBuf,
    count: Cell<usize>,
}

/// A text as the compiler read it.
pub(crate) struct Syntax<'h> {
    /// The text has errors.
    pub invalid: bool,
    tree: Tree,
    enums: &'h Enums,
}
impl Syntax<'_> {
    pub fn root(&self) -> Option<At<'_>> {
        self.tree.root(self.enums)
    }
    /// Every node, a parent before its children.
    pub fn nodes(&self) -> impl Iterator<Item = At<'_>> {
        self.tree.nodes(self.enums)
    }
}

/// Starts the compiler for `work`, which can parse any number of texts with it.
pub(crate) fn parsing<T>(
    compiler: &Value,
    fields: Fields,
    work: impl FnOnce(&Parser) -> Result<T, String>,
) -> Result<T, String> {
    let run = || -> Step<T> {
        let temp = tempfile::tempdir().map_err(host::error)?;
        // The compiler names files by their real path.
        let dir = temp.path().canonicalize().map_err(host::error)?;
        let plan = json!({"compiler":compiler,"fields":fields});
        fs::write(dir.join("plan.json"), plan.to_string()).map_err(host::error)?;
        let mut command = host::command(&dir, &dir).map_err(host::error)?;
        host::run(&mut command, &dir, |host| {
            let parser = Parser {
                host,
                dir: dir.join("texts"),
                count: Cell::new(0),
            };
            work(&parser).map_err(host::error)
        })
    };
    run().map_err(|(_, reply)| reply["reason"].as_str().unwrap_or_default().to_owned())
}

const CONFIG: &str = r#"{"compilerOptions":{"allowJs":true,"jsx":"preserve","noLib":true,"noResolve":true,"types":[]},"files":["#;

impl<'h> Parser<'h> {
    /// Reads `text` as a file whose name has this extension.
    pub fn parse(&self, extension: &str, text: &str) -> Result<Syntax<'h>, String> {
        let number = self.count.replace(self.count.get() + 1);
        let dir = self.dir.join(number.to_string());
        let name = format!("text.{extension}");
        fs::create_dir_all(&dir)
            .and_then(|()| fs::write(dir.join(&name), text))
            .and_then(|()| {
                fs::write(
                    dir.join("tsconfig.json"),
                    format!("{CONFIG}{}]}}", json!(name)),
                )
            })
            .map_err(|e| e.to_string())?;
        let (tree, invalid) = Tree::alone(self.host, &dir.join(name))
            .map_err(|(_, reply)| reply["reason"].as_str().unwrap_or_default().to_owned())?;
        Ok(Syntax {
            invalid,
            tree,
            enums: &self.host.enums,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIELDS: Fields = &[(&["StringLiteral", "Identifier"], &["text"])];

    #[test]
    fn an_alias_of_the_root_serves_the_nested_app() {
        let root = tempfile::tempdir().expect("root");
        let app = root.path().join("app");
        let alias = app.join("node_modules/alias");
        fs::create_dir_all(&alias).expect("alias");
        fs::write(
            root.path().join("package.json"),
            r#"{"dependencies":{"alias":"npm:typescript@7.1.2"}}"#,
        )
        .expect("root");
        assert!(select(&app, root.path()).is_err());
        fs::write(
            alias.join("package.json"),
            r#"{"name":"typescript","version":"7.1.2","exports":{"./ast":"./ast.js","./unstable/sync":"./sync.js"}}"#,
        )
        .expect("install");
        let selected = select(&app, root.path()).expect("compiler");
        assert_eq!(selected["directory"], json!(alias));
        assert_eq!(selected["api"]["sync"], "typescript/unstable/sync");
        assert_eq!(selected["api"]["ast"], "typescript/ast");
    }

    #[test]
    fn each_text_is_read_alone() {
        let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        if !workspace
            .join("node_modules/typescript/package.json")
            .is_file()
        {
            return;
        }
        let compiler = select(&workspace, &workspace).expect("compiler");
        let read = parsing(&compiler, FIELDS, |parser| {
            let good = parser.parse("tsx", r#"import x from "gone"; <b>{"\ud800"}</b>"#)?;
            let bad = parser.parse("ts", "const = 1")?;
            let texts: Vec<_> = good
                .nodes()
                .filter_map(|node| node.text().map(str::to_owned))
                .collect();
            Ok((good.invalid, texts, bad.invalid))
        });
        let texts = ["x", "gone", "b", "\u{fffd}", "b"].map(str::to_owned);
        assert_eq!(read, Ok((false, texts.to_vec(), true)));
    }
}
