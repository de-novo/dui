#!/usr/bin/env python3
"""Prepare, time, and summarize on the boat. Writes evidence next to this file."""

from __future__ import annotations

import difflib
import hashlib
import json
import os
import platform
import shutil
import subprocess
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent
REPO = Path("/home/user/dui")
WS = Path("/tmp/cascade-padding-cost-ws")
TARGET = Path("/tmp/cascade-padding-cost-target")
# New series only. evidence/summary.json keeps the earlier library-only run.
EVIDENCE = ROOT / "evidence" / "recovered-404"
EXPAND = ROOT / "candidate-snapshot" / "expand.mjs"
BINARY = TARGET / "release" / "cascade-padding-cost"
WARMUP = 2
KEPT = 11
PLAN_EVEN = [("stock", "asymmetric"), ("candidate", "asymmetric"), ("candidate", "symmetric"), ("stock", "symmetric")]
PLAN_ODD = [("candidate", "asymmetric"), ("stock", "asymmetric"), ("stock", "symmetric"), ("candidate", "symmetric")]


def run(cmd: list[str], **kwargs) -> subprocess.CompletedProcess[str]:
    print("+", " ".join(cmd), flush=True)
    return subprocess.run(cmd, check=False, text=True, capture_output=True, **kwargs)


def quantile(values: list[float], p: float) -> float | None:
    if not values:
        return None
    xs = sorted(values)
    index = (len(xs) - 1) * p
    lo = int(index)
    hi = min(lo + 1, len(xs) - 1)
    return xs[lo] + (xs[hi] - xs[lo]) * (index - lo)


def stats(values: list[float]) -> dict:
    if not values:
        return {"n": 0}
    q1 = quantile(values, 0.25)
    median = quantile(values, 0.5)
    q3 = quantile(values, 0.75)
    return {
        "n": len(values),
        "min": xs_min(values),
        "q1": q1,
        "median": median,
        "q3": q3,
        "max": max(values),
        "iqr": None if q1 is None or q3 is None else q3 - q1,
        "spreadMaxMin": max(values) - xs_min(values),
    }


def xs_min(values: list[float]) -> float:
    return min(values)


def function_body(source: str, marker: str) -> str:
    start = source.find(marker)
    if start < 0:
        raise SystemExit(f"missing {marker}")
    open_at = source.find("{", start)
    depth = 0
    for index in range(open_at, len(source)):
        if source[index] == "{":
            depth += 1
        elif source[index] == "}":
            depth -= 1
            if depth == 0:
                return source[start : index + 1]
    raise SystemExit(f"unclosed {marker}")


def nonempty_body(source: str) -> int:
    brace = source.find("{")
    body = source[brace + 1 : source.rfind("}")]
    return sum(1 for line in body.splitlines() if line.strip())


def line_change(before: str, after: str) -> dict:
    added = removed = 0
    for line in difflib.ndiff(before.splitlines(), after.splitlines()):
        if line.startswith("+ "):
            added += 1
        elif line.startswith("- "):
            removed += 1
    return {"added": added, "removed": removed}


def nonempty_file(path: Path) -> int:
    return sum(1 for line in path.read_text().splitlines() if line.strip())


def git_status() -> str:
    result = run(["git", "-C", str(REPO), "status", "--porcelain"])
    return result.stdout


def plan_for(round_index: int) -> list[tuple[str, str]]:
    return list(PLAN_EVEN if round_index % 2 == 0 else PLAN_ODD)


def verify_generated() -> dict:
    """The generated candidate must be the parity patch, including load(&f.src)."""
    overlay = (ROOT / "candidate-snapshot" / "padding_expand.rs").read_bytes()
    generated = (WS / "candidate" / "src" / "padding_expand.rs").read_bytes()
    if overlay != generated:
        raise SystemExit("generated padding_expand.rs differs from the parity snapshot")
    if (WS / "candidate" / "src" / "style.rs").read_bytes() != (WS / "stock" / "src" / "style.rs").read_bytes():
        raise SystemExit("candidate style.rs differs from stock")
    built = (WS / "candidate" / "src" / "style" / "built.rs").read_text()
    lib = (WS / "candidate" / "src" / "lib.rs").read_text()
    if built.count("load(&f.src)") != 1 or "load(f.src)" in built.replace("load(&f.src)", ""):
        raise SystemExit("built.rs load() borrow is not the parity &f.src call")
    header = "pub mod padding_expand;\nmod render;\nmod style;\nmod syntax;\n"
    if header not in lib:
        raise SystemExit("candidate lib.rs module header differs")
    expand = EXPAND.read_bytes()
    manifest = {
        "expand.mjs": hashlib.sha256(expand).hexdigest(),
        "package.json": hashlib.sha256((ROOT / "candidate-snapshot" / "package.json").read_bytes()).hexdigest(),
        "package-lock.json": hashlib.sha256((ROOT / "candidate-snapshot" / "package-lock.json").read_bytes()).hexdigest(),
        "padding_expand.rs": hashlib.sha256(overlay).hexdigest(),
    }
    expected = {
        "expand.mjs": "44ba6558d01501cfb4dee69d8c1942711f0c7e8993ab3ddf69b5d8d3acd88bf5",
        "package.json": "295cacc7d499e0e71cf19e43af0f88e37613048ae36b66abac2149abfc5ad749",
        "package-lock.json": "d943b5a859438a783f0e675a8aa364a48429e5144623076eca1eadac5cae45ed",
        "padding_expand.rs": "62511454fa3fc48d1c8cd610e62d845800b5d1e4584de51e3af90d251b015a15",
    }
    if manifest != expected:
        raise SystemExit(f"snapshot hashes differ from the parity copy: {manifest}")
    cargo = (WS / "candidate" / "Cargo.toml").read_text()
    for needle in (
        'tree-sitter = "0.25.10"',
        'tree-sitter-typescript = "0.23.2"',
        'tree-sitter-css = "0.25.0"',
        'serde_json = "1"',
        'sha2 = "0.10"',
        "edition.workspace = true",
    ):
        if needle not in cargo:
            raise SystemExit(f"candidate manifest missing {needle}")
    if "padding_expansion: crate::padding_expand::load(&f.src)?" not in built:
        raise SystemExit("built.rs initializer differs")
    if "crate::padding_expand::decide(" not in built:
        raise SystemExit("built.rs decide() call differs")
    return {"snapshotSha256": manifest, "loadCall": "load(&f.src)", "manifestDepsMatchParity": True}


def cargo_env() -> dict[str, str]:
    env = os.environ.copy()
    env["CARGO_HOME"] = "/usr/local/cargo"
    env["CARGO_TARGET_DIR"] = str(TARGET)
    env["CARGO_TERM_COLOR"] = "never"
    env["CASCADE_PADDING_EXPAND"] = str(EXPAND)
    env["PATH"] = env.get("PATH", "/usr/bin:/bin")
    return env


def main() -> None:
    EVIDENCE.mkdir(parents=True, exist_ok=True)
    before = git_status()
    (EVIDENCE / "product-status-before.txt").write_text(before)
    host = {
        "uname": platform.platform(),
        "node": run(["node", "--version"]).stdout.strip(),
        "npm": run(["npm", "--version"]).stdout.strip(),
        "rustc": run(["rustc", "--version"]).stdout.strip(),
        "cargo": run(["cargo", "--version"]).stdout.strip(),
        "nproc": os.cpu_count(),
        "commitOnVm": run(["git", "-C", str(REPO), "rev-parse", "HEAD"]).stdout.strip(),
        "pin": "0276127126ded559680f2caae34fea582deddc8e",
    }
    npm = run(["npm", "ci", "--omit=dev"], cwd=ROOT / "candidate-snapshot")
    (EVIDENCE / "npm-ci.txt").write_text(npm.stdout + "\n" + npm.stderr)
    if npm.returncode != 0:
        raise SystemExit(f"npm ci failed {npm.returncode}")
    prior_path = ROOT / "evidence" / "summary.json"
    prior_library = json.loads(prior_path.read_text()) if prior_path.exists() else None
    (EVIDENCE / "prior-library-only.json").write_text(
        json.dumps(
            {
                "retainedFrom": "evidence/summary.json",
                "remeasured": False,
                "note": "Earlier lightningcss expandCss, cold node, and import prep. Not mixed into this stock/candidate series.",
                "summary": prior_library,
            },
            indent=2,
        )
        + "\n"
    )

    prepared = run(["python3", str(ROOT / "prepare.py"), str(ROOT), str(WS)])
    (EVIDENCE / "prepare.txt").write_text(prepared.stdout + "\n" + prepared.stderr)
    if prepared.returncode != 0:
        raise SystemExit(f"prepare failed {prepared.returncode}")
    verified = verify_generated()
    (EVIDENCE / "verify.json").write_text(json.dumps(verified, indent=2) + "\n")
    pin = json.loads((WS / "pin.json").read_text())
    env = cargo_env()
    build = run(
        ["cargo", "build", "--release", "--offline", "--manifest-path", str(WS / "Cargo.toml"), "-p", "cascade-padding-cost"],
        cwd=WS,
        env=env,
    )
    if build.returncode != 0:
        build = run(
            ["cargo", "build", "--release", "--manifest-path", str(WS / "Cargo.toml"), "-p", "cascade-padding-cost"],
            cwd=WS,
            env=env,
        )
    (EVIDENCE / "cargo.txt").write_text(build.stdout + "\n" + build.stderr)
    if build.returncode != 0 or not BINARY.exists():
        raise SystemExit(f"cargo failed {build.returncode}")
    digest = hashlib.sha256(BINARY.read_bytes()).hexdigest()
    host["binarySha256"] = digest
    host["binaryBytes"] = BINARY.stat().st_size

    loop = run([str(BINARY), "loop", str(ROOT / "fixture"), str(EVIDENCE)], env=env)
    (EVIDENCE / "loop.txt").write_text(loop.stdout + "\n" + loop.stderr)
    if loop.returncode != 0:
        raise SystemExit(f"loop failed {loop.returncode}")

    process_rows = []
    for round_index in range(WARMUP + KEPT):
        record = "warmup" if round_index < WARMUP else "sample"
        for slot, (arm, fixture) in enumerate(plan_for(round_index)):
            started = time.perf_counter_ns()
            result = run([str(BINARY), "once", arm, fixture, str(ROOT / "fixture")], env=env)
            nanos = time.perf_counter_ns() - started
            parsed = None
            if result.stdout.strip():
                try:
                    parsed = json.loads(result.stdout)
                except json.JSONDecodeError:
                    parsed = None
            process_rows.append({
                "record": record,
                "round": round_index,
                "slot": slot,
                "arm": arm,
                "fixture": fixture,
                "stage": "process-e2e",
                "nanos": nanos,
                "innerNanos": None if parsed is None else parsed.get("nanos"),
                "status": result.returncode,
                "modelSha256": None if parsed is None else parsed.get("modelSha256"),
                "modelBytes": None if parsed is None else parsed.get("modelBytes"),
                "executionId": None if parsed is None else parsed.get("executionId"),
                "transformCalls": None if parsed is None else parsed.get("transformCalls"),
                "lookupFile": None if parsed is None else parsed.get("lookupFile"),
                "declarationsMatchVisitor": None if parsed is None else parsed.get("declarationsMatchVisitor"),
                "linkedExecutions": None if parsed is None else parsed.get("linkedExecutions"),
                "padding": None if parsed is None else parsed.get("padding"),
                "error": None if parsed is None else parsed.get("error"),
                "stderr": "" if result.returncode == 0 else result.stderr[:500],
            })
    (EVIDENCE / "process-rows.jsonl").write_text("".join(json.dumps(row) + "\n" for row in process_rows))

    extract_rows = [
        json.loads(line)
        for line in (EVIDENCE / "extract-rows.jsonl").read_text().splitlines()
        if line.strip()
    ]
    groups: dict[tuple, list[float]] = {}
    for row in extract_rows:
        if row.get("record") != "sample" or row.get("error"):
            continue
        groups.setdefault((row["stage"], row["arm"], row["fixture"]), []).append(row["nanos"] / 1e6)
    for row in process_rows:
        if row.get("record") != "sample" or row.get("status") != 0 or row.get("error"):
            continue
        groups.setdefault((row["stage"], row["arm"], row["fixture"]), []).append(row["nanos"] / 1e6)
        if isinstance(row.get("innerNanos"), (int, float)):
            groups.setdefault(("process-e2e-inner", row["arm"], row["fixture"]), []).append(row["innerNanos"] / 1e6)
    summary_rows = []
    for key in sorted(groups):
        stage, arm, fixture = key
        item = stats(groups[key])
        item.update({"stage": stage, "arm": arm, "fixture": fixture, "unit": "ms"})
        summary_rows.append(item)

    stock_built = (WS / "stock" / "src" / "style" / "built.rs").read_text()
    candidate_built = (WS / "candidate" / "src" / "style" / "built.rs").read_text()
    stock_lib = (WS / "stock" / "src" / "lib.rs").read_text()
    candidate_lib = (WS / "candidate" / "src" / "lib.rs").read_text()
    overlay = (ROOT / "candidate-snapshot" / "padding_expand.rs").read_text()
    expand = EXPAND.read_text()
    counts = {
        "shorthandBodyNonEmpty": pin["shorthandBodyNonEmpty"],
        "shorthandSha256": pin["shorthandSha256"],
        "shorthandKept": pin["candidateShorthandIdentical"],
        "builtRs": line_change(stock_built, candidate_built),
        "libRs": line_change(stock_lib, candidate_lib),
        "paddingExpandRsNonEmpty": nonempty_file(ROOT / "candidate-snapshot" / "padding_expand.rs"),
        "loadBodyNonEmpty": nonempty_body(function_body(overlay, "pub fn load")),
        "decideBodyNonEmpty": nonempty_body(function_body(overlay, "pub fn decide")),
        "expandCssBodyNonEmpty": nonempty_body(function_body(expand, "export function expandCss")),
        "expandMjsNonEmpty": nonempty_file(EXPAND),
        "productAdded": 0,
        "productDeleted": 0,
        "cargoTomlRewrite": "workspace inheritance replaced with the pin's version numbers so the copy can compile outside the product workspace",
    }
    after = git_status()
    (EVIDENCE / "product-status-after.txt").write_text(after)
    host["productStatusUnchanged"] = before == after
    pkg = json.loads((ROOT / "candidate-snapshot" / "node_modules" / "lightningcss" / "package.json").read_text())
    host["lightningcss"] = {
        "version": pkg.get("version"),
        "license": pkg.get("license"),
    }
    host["clock"] = {
        "inProcess": "Instant around extract_at_width only. serde_json and padding projection are outside. Candidate load() starts node inside that Instant. Stock does not.",
        "processWall": "Python perf_counter_ns around the fresh once process, same argv shape for both arms.",
        "processInner": "The same Instant, copied from the child JSON nanos field.",
        "warmupDiscarded": WARMUP,
        "kept": KEPT,
        "interleaveEven": PLAN_EVEN,
        "interleaveOdd": PLAN_ODD,
        "width": None,
        "browser": False,
    }
    identities = []
    for stage, rows in (("extract-at-width", extract_rows), ("process-e2e", process_rows)):
        for arm in ("stock", "candidate"):
            for fixture in ("asymmetric", "symmetric"):
                kept = [
                    row for row in rows
                    if row.get("record") == "sample" and row.get("arm") == arm and row.get("fixture") == fixture
                    and not row.get("error") and row.get("status", 0) == 0
                    and isinstance(row.get("modelSha256"), str) and len(row["modelSha256"]) == 64
                ]
                hashes = sorted({row["modelSha256"] for row in kept})
                identities.append({
                    "stage": stage,
                    "arm": arm,
                    "fixture": fixture,
                    "n": len(kept),
                    "modelSha256": hashes,
                })
    report = {
        "host": host,
        "pin": pin,
        "verified": verified,
        "counts": counts,
        "summaryMs": summary_rows,
        "schemaIdentity": identities,
        "priorLibraryOnly": "evidence/summary.json and evidence/bundle.json; not remeasured",
        "extractErrors": [row for row in extract_rows if row.get("error")],
        "processErrors": [row for row in process_rows if row.get("record") == "sample" and (row.get("status") != 0 or row.get("error"))],
    }
    (EVIDENCE / "summary.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(summary_rows, indent=2))
    print("product status unchanged", before == after)
    short = [item for item in identities if item["n"] < KEPT or len(item["modelSha256"]) != 1]
    if report["extractErrors"] or report["processErrors"] or short:
        raise SystemExit(f"series incomplete: errors={len(report['extractErrors'])+len(report['processErrors'])} short={short}")


if __name__ == "__main__":
    main()
