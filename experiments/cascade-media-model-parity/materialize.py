#!/usr/bin/env python3
"""Build a scratch dui-lang-typescript whose width_query consults a decision map.

The scratch tree is generated under generated/scratch and is not a product edit.
built.rs must still be git blob 03250028a6bf760d31e8fe353f71ea245afb9fdf.
The pinned width_query body is kept as width_query_pinned. The wrapper returns
the map decision. media_statement records the raw node text and skips.
"""

from __future__ import annotations

import hashlib
import shutil
import subprocess
from pathlib import Path

COMMIT = "0276127126ded559680f2caae34fea582deddc8e"
BLOB = "03250028a6bf760d31e8fe353f71ea245afb9fdf"
FUNCTION_SHA256 = "d60caef511986dbc1d24a7e77377fd2f64a4665882c0b38e121f97835728faa1"
MARKER = "fn width_query(raw: &str, width: u32) -> Option<bool> {"
MEDIA = """                "media_statement" => {
                    if let [query, body] = parts.as_slice() {
                        let matches = width.and_then(|w| width_query(f.text(*query), w));
                        if matches != Some(false) {
                            stack.push((*body, selector, layer, uncertain || matches.is_none()));
                        }
                    } else {
                        stack.extend(parts.into_iter().rev().map(|p| (p, selector, layer, true)));
                    }
                }"""
MEDIA_LOGGED = """                "media_statement" => {
                    if let [query, body] = parts.as_slice() {
                        let raw = f.text(*query);
                        crate::decision_map::note_query(raw, query.kind());
                        let matches = width.and_then(|w| width_query(raw, w));
                        if matches != Some(false) {
                            stack.push((*body, selector, layer, uncertain || matches.is_none()));
                        }
                    } else {
                        let skipped = parts
                            .iter()
                            .map(|part| (part.kind(), f.text(*part)))
                            .collect::<Vec<_>>();
                        crate::decision_map::note_skip(&skipped);
                        stack.extend(parts.into_iter().rev().map(|p| (p, selector, layer, true)));
                    }
                }"""
LIB_OLD = "mod render;\nmod style;\nmod syntax;\n"
LIB_NEW = "mod render;\nmod style;\nmod syntax;\npub mod decision_map;\n"
CARGO = """[package]
name = "cascade-media-scratch"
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

ROOT = Path(__file__).resolve().parent


def repo_root() -> Path:
    current = ROOT
    for candidate in [current, *current.parents]:
        if (candidate / ".git").exists():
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


def extract_function(source: str) -> str:
    start = source.find(MARKER)
    if start < 0:
        raise SystemExit("built.rs has no width_query")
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
    raise SystemExit("width_query has no closing brace")


def main() -> None:
    repo = repo_root()
    spec = f"{COMMIT}:crates/dui-lang-typescript/src/style/built.rs"
    blob = git(repo, "rev-parse", spec).strip()
    head_blob = git(repo, "rev-parse", "HEAD:crates/dui-lang-typescript/src/style/built.rs").strip()
    source_path = repo / "crates/dui-lang-typescript/src/style/built.rs"
    worktree_blob = git(repo, "hash-object", str(source_path)).strip()
    if blob != BLOB or head_blob != BLOB or worktree_blob != BLOB:
        raise SystemExit(
            f"built.rs blob is commit {blob}, HEAD {head_blob}, worktree {worktree_blob}, expected {BLOB}"
        )
    source = source_path.read_text()
    function = extract_function(source)
    digest = hashlib.sha256(function.encode()).hexdigest()
    if digest != FUNCTION_SHA256:
        raise SystemExit(f"width_query sha256 is {digest}, expected {FUNCTION_SHA256}")
    if source.count(MEDIA) != 1:
        raise SystemExit("media_statement arm was not found once")
    pinned_preview = function.replace(
        MARKER,
        "fn width_query_pinned(raw: &str, width: u32) -> Option<bool> {",
        1,
    )
    if pinned_preview[pinned_preview.find("{") :] != function[function.find("{") :]:
        raise SystemExit("renaming width_query changed its body")
    lib = (repo / "crates/dui-lang-typescript/src/lib.rs").read_text()
    if lib.count(LIB_OLD) != 1:
        raise SystemExit("lib.rs module header changed")

    dest = ROOT / "generated" / "scratch"
    if dest.exists():
        shutil.rmtree(dest)
    dest.parent.mkdir(parents=True, exist_ok=True)
    shutil.copytree(
        repo / "crates/dui-lang-typescript/src",
        dest / "src",
        ignore=shutil.ignore_patterns("target"),
    )
    (dest / "Cargo.toml").write_text(CARGO)
    overlay = (ROOT / "scratch-overlay" / "decision_map.rs").read_text()
    (dest / "src" / "decision_map.rs").write_text(overlay)

    built = (dest / "src" / "style" / "built.rs").read_text()
    pinned = function.replace(MARKER, "fn width_query_pinned(raw: &str, width: u32) -> Option<bool> {", 1)
    wrapper = (
        "fn width_query(raw: &str, width: u32) -> Option<bool> {\n"
        "    let pinned = width_query_pinned(raw, width);\n"
        "    crate::decision_map::decide(raw, width, pinned)\n"
        "}\n\n"
        + pinned
    )
    built = built.replace(function, wrapper, 1)
    built = built.replace(MEDIA, MEDIA_LOGGED, 1)
    (dest / "src" / "style" / "built.rs").write_text(built)
    lib_out = (dest / "src" / "lib.rs").read_text().replace(LIB_OLD, LIB_NEW, 1)
    (dest / "src" / "lib.rs").write_text(lib_out)

    patched = (dest / "src" / "style" / "built.rs").read_text()
    if "fn width_query_pinned(" not in patched or patched.count("fn width_query(") != 1:
        raise SystemExit("width_query patch did not leave one wrapper and one pinned function")
    if "crate::decision_map::decide" not in patched or "note_skip" not in patched:
        raise SystemExit("instrumentation was not inserted")
    print(f"scratch {dest}")
    print(f"blob {BLOB}")
    print(f"width_query {FUNCTION_SHA256}")


if __name__ == "__main__":
    main()
