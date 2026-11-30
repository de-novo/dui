#!/usr/bin/env python3
"""Build a standalone pin workspace and apply the parity padding patch.

Reads the pin from /home/user/dui. Writes only under the destination passed
on argv. Does not edit the product checkout or the parity directory.
"""

from __future__ import annotations

import hashlib
import json
import shutil
import subprocess
import sys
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
SHORTHAND = "fn shorthand(name: &str, raw: &str) -> Option<Vec<(P, V)>> {"
REPO = Path("/home/user/dui")


def require_once(text: str, needle: str, label: str) -> None:
    count = text.count(needle)
    if count != 1:
        raise SystemExit(f"{label} occurred {count} times")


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


def nonempty_body(source: str) -> int:
    brace = source.find("{")
    body = source[brace + 1 : source.rfind("}")]
    return sum(1 for line in body.splitlines() if line.strip())


def git(*args: str) -> str:
    result = subprocess.run(
        ["git", "-C", str(REPO), *args],
        check=True,
        capture_output=True,
        text=True,
    )
    return result.stdout


def write_manifests(dest: Path) -> None:
    (dest / "Cargo.toml").write_text(
        """[workspace]
members = ["core", "stock", "candidate", "cost"]
resolver = "3"

[workspace.package]
edition = "2024"
license = "Apache-2.0"
version = "0.2.0"

[profile.release]
lto = false
codegen-units = 16
"""
    )
    (dest / "core" / "Cargo.toml").write_text(
        """[package]
name = "dui-core"
version.workspace = true
edition.workspace = true
license.workspace = true
publish = false

[dependencies]
csv = "1"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
sha2 = "0.10"
"""
    )
    lang = """[package]
name = "{name}"
version.workspace = true
edition.workspace = true
license.workspace = true
publish = false

[dependencies]
dui-core = {{ path = "../core" }}
serde_json = "1"
sha2 = "0.10"
tree-sitter = "0.25.10"
tree-sitter-typescript = "0.23.2"
tree-sitter-css = "0.25.0"
"""
    (dest / "stock" / "Cargo.toml").write_text(lang.format(name="padding-cost-stock"))
    (dest / "candidate" / "Cargo.toml").write_text(lang.format(name="padding-cost-candidate"))
    (dest / "cost" / "Cargo.toml").write_text(
        """[package]
name = "cascade-padding-cost"
version.workspace = true
edition.workspace = true
license.workspace = true
publish = false

[[bin]]
name = "cascade-padding-cost"
path = "src/main.rs"

[dependencies]
padding-cost-stock = { path = "../stock" }
padding-cost-candidate = { path = "../candidate" }
serde_json = "1"
sha2 = "0.10"
"""
    )


def main() -> None:
    root = Path(sys.argv[1]).resolve()
    dest = Path(sys.argv[2]).resolve()
    overlay = (root / "candidate-snapshot" / "padding_expand.rs").read_text()
    if "expansions.json" in overlay or "decision-map" in overlay:
        raise SystemExit("overlay names a lookup file")
    if dest.exists():
        shutil.rmtree(dest)
    pin = dest / "pin"
    pin.mkdir(parents=True)
    archive = subprocess.run(
        ["git", "-C", str(REPO), "archive", COMMIT, "crates/dui-core", "crates/dui-lang-typescript"],
        check=True,
        capture_output=True,
    )
    subprocess.run(["tar", "-x", "-C", str(pin)], input=archive.stdout, check=True)
    style_blob = git("rev-parse", f"{COMMIT}:crates/dui-lang-typescript/src/style.rs").strip()
    built_blob = git("rev-parse", f"{COMMIT}:crates/dui-lang-typescript/src/style/built.rs").strip()
    if (style_blob, built_blob) != (STYLE_BLOB, BUILT_BLOB):
        raise SystemExit(f"pin blobs {style_blob} {built_blob}")
    core_src = pin / "crates" / "dui-core" / "src"
    lang_src = pin / "crates" / "dui-lang-typescript" / "src"
    shutil.copytree(core_src, dest / "core" / "src")
    shutil.copytree(lang_src, dest / "stock" / "src")
    shutil.copytree(lang_src, dest / "candidate" / "src")
    cost_src = dest / "cost" / "src"
    cost_src.mkdir(parents=True)
    shutil.copy(root / "harness" / "src" / "main.rs", cost_src / "main.rs")
    write_manifests(dest)
    lib_path = dest / "candidate" / "src" / "lib.rs"
    built_path = dest / "candidate" / "src" / "style" / "built.rs"
    lib = lib_path.read_text()
    built = built_path.read_text()
    require_once(lib, LIB_OLD, "lib.rs module header")
    require_once(built, STRUCT_OLD, "viewport field")
    require_once(built, VIEWPORT_OLD, "viewport initializer")
    require_once(built, VALUE_OLD, "value() entry")
    lib_path.write_text(lib.replace(LIB_OLD, LIB_NEW, 1))
    patched = built.replace(STRUCT_OLD, STRUCT_NEW, 1)
    patched = patched.replace(VIEWPORT_OLD, VIEWPORT_NEW, 1)
    patched = patched.replace(VALUE_OLD, VALUE_NEW, 1)
    if patched.count("padding_expansion") != 3 or patched.count("fn value(") != 1:
        raise SystemExit("built.rs patch did not apply")
    built_path.write_text(patched)
    (dest / "candidate" / "src" / "padding_expand.rs").write_text(overlay)
    shorthand = function_body((dest / "stock" / "src" / "style.rs").read_text(), SHORTHAND)
    candidate_shorthand = function_body(
        (dest / "candidate" / "src" / "style.rs").read_text(), SHORTHAND
    )
    if shorthand != candidate_shorthand:
        raise SystemExit("candidate shorthand body differs from stock")
    stock_built = (dest / "stock" / "src" / "style" / "built.rs").read_text()
    added = patched.count("\n") - stock_built.count("\n")
    report = {
        "commit": COMMIT,
        "styleBlob": style_blob,
        "builtBlob": built_blob,
        "shorthandSha256": hashlib.sha256(shorthand.encode()).hexdigest(),
        "shorthandBodyNonEmpty": nonempty_body(shorthand),
        "candidateShorthandIdentical": True,
        "builtRsLineDelta": added,
        "libRsLineDelta": lib_path.read_text().count("\n") - lib.count("\n"),
        "overlaySha256": hashlib.sha256(overlay.encode()).hexdigest(),
        "productCheckoutUntouched": True,
    }
    (dest / "pin.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report))


if __name__ == "__main__":
    main()
