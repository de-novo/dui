#!/usr/bin/env python3
"""Build or reuse pin binaries. Restore every scratch file this script writes."""

import hashlib
import os
import shutil
import subprocess
from pathlib import Path

PIN = "0276127126ded559680f2caae34fea582deddc8e"
ROOT = Path("/home/user/cascade-specificity-guard")
BIN = ROOT / "bin"
OUT = Path("/home/user/cascade-tsx-out")
KNOWN = {
    "stock-dui": "ef25f40314dc9dbd478d6095f37f54a2ff3594df21b2b44f34849298e97fba1d",
    "candidate-dui": "a90a33d06ba2f0f5edbba8a4478ec4e23cc2be554b66d2d92bd627c7bc0bdb54",
}
TRACE = """fn simple_selector_weight(sel: &str) -> Option<u32> {
    let parsed = simplecss::Selector::parse(sel);
    if let Ok(path) = std::env::var("DUI_SPECIFICITY_TRACE") {
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            use std::io::Write;
            match parsed.as_ref().map(|selector| selector.specificity()) {
                Some([a, b, c]) => {
                    let _ = writeln!(file, "{sel}\\t{a},{b},{c}");
                }
                None => {
                    let _ = writeln!(file, "{sel}\\tnone");
                }
            }
        }
    }
    let [a, b, c] = parsed?.specificity();
    Some(u32::from(a) << 20 | u32::from(b) << 10 | u32::from(c))
}
"""


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def replace_function(text: str, new_function: str) -> str:
    start = text.index("fn simple_selector_weight")
    brace = text.index("{", start)
    depth = 0
    end = None
    for index in range(brace, len(text)):
        if text[index] == "{":
            depth += 1
        elif text[index] == "}":
            depth -= 1
            if depth == 0:
                end = index + 1
                break
    if end is None:
        raise SystemExit("simple_selector_weight is not closed")
    return text[:start] + new_function.strip() + "\n" + text[end:]


def ensure_dependency(toml: str) -> str:
    line = 'simplecss = "=0.2.2"\n'
    if 'simplecss = "=0.2.2"' in toml:
        return toml
    needle = "tree-sitter-css.workspace = true\n"
    if needle not in toml:
        raise SystemExit("pin Cargo.toml has no tree-sitter-css dependency")
    return toml.replace(needle, needle + line, 1)


def run(cmd, cwd, env):
    print("+", " ".join(cmd), flush=True)
    subprocess.check_call(cmd, cwd=cwd, env=env)


def build(src: Path, function_text: str, dest: Path, locked: bool) -> None:
    built = src / "crates/dui-lang-typescript/src/style/built.rs"
    toml = src / "crates/dui-lang-typescript/Cargo.toml"
    lock = src / "Cargo.lock"
    backups = {path: path.read_bytes() for path in (built, toml, lock)}
    env = os.environ.copy()
    env["CARGO_BUILD_JOBS"] = "4"
    env["CARGO_TERM_COLOR"] = "never"
    shared_target = Path("/home/user/cascade-tsx-src/target")
    if shared_target.is_dir() and src != Path("/home/user/cascade-tsx-src"):
        env["CARGO_TARGET_DIR"] = str(shared_target)
    try:
        built.write_text(replace_function(built.read_text(), function_text))
        toml.write_text(ensure_dependency(toml.read_text()))
        command = ["cargo", "build", "-p", "dui"]
        if locked:
            command.append("--locked")
        run(command, src, env)
        target = Path(env.get("CARGO_TARGET_DIR", src / "target"))
        shutil.copy2(target / "debug/dui", dest)
    finally:
        for path, data in backups.items():
            path.write_bytes(data)


def scratch() -> Path:
    existing = Path("/home/user/cascade-tsx-src")
    if (existing / ".git").is_dir():
        head = subprocess.check_output(
            ["git", "-C", str(existing), "rev-parse", "HEAD"], text=True
        ).strip()
        if head == PIN:
            # Untracked files from the earlier fixture run stay in place.
            return existing
        print(f"leave {existing} head={head}")
    dest = Path("/home/user/cascade-specificity-src")
    if not (dest / ".git").is_dir():
        run(["git", "clone", "/home/user/dui", str(dest)], ROOT, os.environ.copy())
        run(["git", "-C", str(dest), "checkout", "--detach", PIN], ROOT, os.environ.copy())
    head = subprocess.check_output(
        ["git", "-C", str(dest), "rev-parse", "HEAD"], text=True
    ).strip()
    if head != PIN:
        raise SystemExit(f"{dest} is {head}")
    return dest


def main() -> None:
    BIN.mkdir(parents=True, exist_ok=True)
    reused = True
    for name, digest in KNOWN.items():
        source = OUT / name
        if source.is_file() and sha256(source) == digest:
            shutil.copy2(source, BIN / name)
            print(f"reused {name} {digest}")
        else:
            print(f"need build {name}")
            reused = False
    src = scratch()
    print(f"scratch {src}")
    before = subprocess.check_output(
        ["git", "-C", str(src), "status", "--porcelain"], text=True
    )
    candidate = (ROOT / "candidate.rs").read_text()
    if not reused:
        build(src, candidate, BIN / "candidate-dui", locked=False)
        env = os.environ.copy()
        env["CARGO_BUILD_JOBS"] = "4"
        env["CARGO_TERM_COLOR"] = "never"
        shared_target = Path("/home/user/cascade-tsx-src/target")
        if shared_target.is_dir() and src != Path("/home/user/cascade-tsx-src"):
            env["CARGO_TARGET_DIR"] = str(shared_target)
        run(["cargo", "build", "--locked", "-p", "dui"], src, env)
        target = Path(env.get("CARGO_TARGET_DIR", src / "target"))
        shutil.copy2(target / "debug/dui", BIN / "stock-dui")
    build(src, TRACE, BIN / "candidate-trace-dui", locked=False)
    dirty = subprocess.check_output(
        ["git", "-C", str(src), "status", "--porcelain"], text=True
    )
    if dirty != before:
        raise SystemExit(f"scratch status changed:\n{dirty}")
    lines = []
    for path in sorted(BIN.iterdir()):
        if path.is_file():
            lines.append(f"{sha256(path)}  {path.name}")
    (ROOT / "evidence/built-binaries.sha256").write_text("\n".join(lines) + "\n")
    print("\n".join(lines))


if __name__ == "__main__":
    main()
