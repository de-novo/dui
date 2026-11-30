#!/usr/bin/env python3
"""Clean paired release measurements for the cascade matcher wasm probe.

Set CASCADE_MATCHER_MEASURE=1. The timed section is offline and uses an empty
target directory for each side. See README.md for the cache protocol.
"""

import hashlib
import json
import os
import platform
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent
MANIFEST = ROOT / "Cargo.toml"
EVIDENCE = ROOT / "evidence"
TARGET_NAME = "wasm32-unknown-unknown"
WASM_NAME = "cascade_matcher_wasm.wasm"


def run(cmd, env, timed):
    started = time.perf_counter()
    completed = subprocess.run(cmd, cwd=ROOT, env=env, check=False)
    seconds = time.perf_counter() - started
    if completed.returncode != 0:
        raise SystemExit(f"command failed ({completed.returncode}): {' '.join(cmd)}")
    return seconds if timed else None


def cargo_env(target_dir):
    env = os.environ.copy()
    env["CARGO_TARGET_DIR"] = str(target_dir)
    env["CARGO_INCREMENTAL"] = "0"
    env.pop("RUSTC_WRAPPER", None)
    env.pop("CARGO_BUILD_RUSTC_WRAPPER", None)
    return env


def sha256(path):
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def build_side(name, features, keep_root):
    target_dir = Path(tempfile.mkdtemp(prefix=f"cascade-matcher-{name}-", dir=keep_root))
    env = cargo_env(target_dir)
    cmd = [
        "cargo",
        "build",
        "--release",
        "--locked",
        "--offline",
        "--target",
        TARGET_NAME,
        "--manifest-path",
        str(MANIFEST),
    ]
    if features:
        cmd.extend(["--features", features])
    seconds = run(cmd, env, timed=True)
    wasm = target_dir / TARGET_NAME / "release" / WASM_NAME
    if not wasm.is_file():
        raise SystemExit(f"missing wasm artifact: {wasm}")
    dest = EVIDENCE / f"{name}.wasm"
    shutil.copy2(wasm, dest)
    record = {
        "name": name,
        "features": features or "",
        "seconds": seconds,
        "wasmBytes": dest.stat().st_size,
        "sha256": sha256(dest),
        "artifact": str(dest),
    }
    shutil.rmtree(target_dir)
    return record


def proof(expect, wasm):
    completed = subprocess.run(
        ["node", str(ROOT / "proof.mjs"), expect, str(wasm)],
        cwd=ROOT,
        check=False,
        text=True,
        capture_output=True,
    )
    payload = completed.stdout.strip()
    parsed = json.loads(payload) if payload else {"stdout": completed.stdout, "stderr": completed.stderr}
    parsed["exitCode"] = completed.returncode
    return parsed


def main():
    if os.environ.get("CASCADE_MATCHER_MEASURE") != "1":
        print("refusing to build: set CASCADE_MATCHER_MEASURE=1 on a free measurement host", file=sys.stderr)
        return 2
    EVIDENCE.mkdir(exist_ok=True)
    fetch_env = os.environ.copy()
    fetch_env.pop("CARGO_NET_OFFLINE", None)
    run(
        ["cargo", "fetch", "--locked", "--target", TARGET_NAME, "--manifest-path", str(MANIFEST)],
        fetch_env,
        timed=False,
    )
    scratch = Path(tempfile.mkdtemp(prefix="cascade-matcher-targets-"))
    try:
        without = build_side("without-match", "", scratch)
        with_match = build_side("with-match", "invoke-match", scratch)
    finally:
        shutil.rmtree(scratch, ignore_errors=True)
    without_proof = proof("without", EVIDENCE / "without-match.wasm")
    with_proof = proof("with", EVIDENCE / "with-match.wasm")
    delta = with_match["wasmBytes"] - without["wasmBytes"]
    proofs_ok = without_proof.get("ok") is True and with_proof.get("ok") is True
    status = "measured" if proofs_ok else "failed"
    result = {
        "status": status,
        "selectors": "0.43.0",
        "cssparser": "0.38.0",
        "wasmBytesDelta": delta,
        "order": ["without-match", "with-match"],
        "without": without,
        "with": with_match,
        "proof": {"without": without_proof, "with": with_proof},
        "host": {
            "system": platform.system(),
            "machine": platform.machine(),
            "python": platform.python_version(),
        },
        "tools": {
            "rustc": subprocess.check_output(["rustc", "-Vv"], text=True),
            "node": subprocess.check_output(["node", "--version"], text=True).strip(),
        },
        "profile": {
            "target": TARGET_NAME,
            "lto": "fat",
            "codegenUnits": 1,
            "optLevel": 3,
            "panic": "abort",
            "strip": "symbols",
            "incremental": False,
        },
    }
    (EVIDENCE / "result.json").write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps({"status": result["status"], "wasmBytesDelta": delta}))
    return 0 if status == "measured" else 1


if __name__ == "__main__":
    sys.exit(main())
