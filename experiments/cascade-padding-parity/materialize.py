#!/usr/bin/env python3
"""Copy the pinned extractor and intercept padding shorthand values.

The scratch tree is generated under generated/scratch. It is not a product edit.
Stock behavior stays in the path dependency on dui-lang-typescript.
"""

from __future__ import annotations

import hashlib
import json
import shutil
import subprocess
from pathlib import Path

COMMIT = "0276127126ded559680f2caae34fea582deddc8e"
STYLE_BLOB = "38e091dad14e045162715b1f482803044afd0293"
BUILT_BLOB = "03250028a6bf760d31e8fe353f71ea245afb9fdf"
LIB_OLD = "mod render;\nmod style;\nmod syntax;\n"
LIB_NEW = "pub mod padding_expand;\nmod render;\nmod style;\nmod syntax;\n"
VIEWPORT_OLD = "            viewport_width: width,\n"
VIEWPORT_NEW = (
    "            viewport_width: width,\n"
    "            padding_expansion: crate::padding_expand::load(&f.src)?,\n"
)
STRUCT_OLD = "    viewport_width: Option<u32>,\n"
STRUCT_NEW = (
    "    viewport_width: Option<u32>,\n"
    "    padding_expansion: crate::padding_expand::Expansion,\n"
)
VALUE_OLD = "    ) -> Option<V> {\n        let raw = rule.value;\n"
VALUE_NEW = """    ) -> Option<V> {
        if let Some(adopted) = crate::padding_expand::decide(
            &self.padding_expansion,
            property,
            rule.name,
            self.horizontal_block,
        ) {
            return adopted;
        }
        let raw = rule.value;
"""
CARGO = """[package]
name = "cascade-padding-scratch"
version = "0.2.0"
edition = "2024"
license = "Apache-2.0"
publish = false
description = "Generated scratch copy. Research only. Version matches dui-lang-typescript 0.2.0."

[workspace]

[dependencies]
dui-core = { path = "../../../../crates/dui-core" }
serde_json = "1"
sha2 = "0.10"
tree-sitter = "0.25.10"
tree-sitter-typescript = "0.23.2"
tree-sitter-css = "0.25.0"
"""
SHORTHAND = "fn shorthand(name: &str, raw: &str) -> Option<Vec<(P, V)>> {"

ROOT = Path(__file__).resolve().parent


def repo_root() -> Path:
    current = ROOT
    for candidate in [current, *current.parents]:
        if (candidate / ".git").exists() or (candidate / ".git").is_file():
            return candidate
    raise SystemExit("no git repository above the experiment")


def git(repo: Path, *args: str) -> str:
    result = subprocess.run(
        ["git", "-C", str(repo), *args],
        check=True,
        capture_output=True,
        text=True,
    )
    return result.stdout


def function_body(source: str, marker: str) -> str:
    start = source.find(marker)
    if start < 0:
        raise SystemExit(f"missing {marker}")
    open_at = source.find("{", start)
    depth = 0
    for index in range(open_at, len(source)):
        byte = source[index]
        if byte == "{":
            depth += 1
        elif byte == "}":
            depth -= 1
            if depth == 0:
                return source[start : index + 1]
    raise SystemExit(f"{marker} has no closing brace")


def require_once(text: str, needle: str, label: str) -> None:
    if text.count(needle) != 1:
        raise SystemExit(f"{label} occurred {text.count(needle)} times")


def main() -> None:
    repo = repo_root()
    style_spec = f"{COMMIT}:crates/dui-lang-typescript/src/style.rs"
    built_spec = f"{COMMIT}:crates/dui-lang-typescript/src/style/built.rs"
    style_blob = git(repo, "rev-parse", style_spec).strip()
    built_blob = git(repo, "rev-parse", built_spec).strip()
    worktree_style = git(repo, "hash-object", str(repo / "crates/dui-lang-typescript/src/style.rs")).strip()
    worktree_built = git(
        repo, "hash-object", str(repo / "crates/dui-lang-typescript/src/style/built.rs")
    ).strip()
    if (style_blob, worktree_style) != (STYLE_BLOB, STYLE_BLOB):
        raise SystemExit(f"style.rs blob commit {style_blob} worktree {worktree_style}")
    if (built_blob, worktree_built) != (BUILT_BLOB, BUILT_BLOB):
        raise SystemExit(f"built.rs blob commit {built_blob} worktree {worktree_built}")
    diff = git(
        repo,
        "diff",
        "--stat",
        COMMIT,
        "--",
        "crates/dui-lang-typescript",
        "crates/dui-core",
    )
    if diff.strip():
        raise SystemExit(f"extractor crates differ from {COMMIT}:\n{diff}")
    style = (repo / "crates/dui-lang-typescript/src/style.rs").read_text()
    shorthand = function_body(style, SHORTHAND)
    lib = (repo / "crates/dui-lang-typescript/src/lib.rs").read_text()
    built = (repo / "crates/dui-lang-typescript/src/style/built.rs").read_text()
    require_once(lib, LIB_OLD, "lib.rs module header")
    require_once(built, STRUCT_OLD, "viewport field")
    require_once(built, VIEWPORT_OLD, "viewport initializer")
    require_once(built, VALUE_OLD, "value() entry")

    dest = ROOT / "generated" / "scratch"
    if dest.exists():
        shutil.rmtree(dest)
    dest.parent.mkdir(parents=True, exist_ok=True)
    shutil.copytree(repo / "crates/dui-lang-typescript/src", dest / "src")
    (dest / "Cargo.toml").write_text(CARGO)
    overlay = (ROOT / "scratch-overlay" / "padding_expand.rs").read_text()
    (dest / "src" / "padding_expand.rs").write_text(overlay)
    lib_path = dest / "src" / "lib.rs"
    lib_path.write_text(lib_path.read_text().replace(LIB_OLD, LIB_NEW, 1))
    built_path = dest / "src" / "style" / "built.rs"
    patched = built_path.read_text().replace(STRUCT_OLD, STRUCT_NEW, 1)
    patched = patched.replace(VIEWPORT_OLD, VIEWPORT_NEW, 1)
    patched = patched.replace(VALUE_OLD, VALUE_NEW, 1)
    if "padding_expansion" not in patched or patched.count("fn value(") != 1:
        raise SystemExit("built.rs patch did not apply")
    built_path.write_text(patched)
    evidence = ROOT / "evidence"
    evidence.mkdir(parents=True, exist_ok=True)
    (evidence / "pin.json").write_text(
        json.dumps(
            {
                "commit": COMMIT,
                "styleBlob": STYLE_BLOB,
                "builtBlob": BUILT_BLOB,
                "shorthandSha256": hashlib.sha256(shorthand.encode()).hexdigest(),
                "crateDiff": "",
                "scratch": "generated/scratch",
                "stock": "dui-lang-typescript path dependency, same blobs",
            },
            indent=2,
        )
        + "\n"
    )
    print("materialized", dest)


if __name__ == "__main__":
    main()
