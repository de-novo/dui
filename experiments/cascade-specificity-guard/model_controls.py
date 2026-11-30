#!/usr/bin/env python3
"""Run pinned dui model controls for the public simplecss adapter.

The official check:tsx-model corpus is intentionally not invoked.
"""

import hashlib
import json
import os
import subprocess
import sys
import time
from pathlib import Path
from typing import Optional

PIN = "0276127126ded559680f2caae34fea582deddc8e"
HOME = """export function App() { return <div className="card" id="home">Example</div>; }
"""
SECTION = """export function App() { return <section><div className="card">Example</div></section>; }
"""
CLASS_C = """export function App() { return <div className="c" id="home">Example</div>; }
"""
CLASS_C_ONLY = """export function App() { return <div className="c">Example</div>; }
"""


def classes(count: int) -> str:
    return " ".join([".c"] * count)


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def padding(payload: bytes):
    try:
        value = json.loads(payload)
    except json.JSONDecodeError:
        return None
    found = []

    def walk(node):
        if isinstance(node, dict):
            property_name = node.get("property")
            if (
                isinstance(property_name, str)
                and property_name.startswith("padding")
                and "value" in node
                and "from" in node
            ):
                found.append(
                    {
                        "property": property_name,
                        "value": node["value"],
                        "from": node["from"],
                    }
                )
            for child in node.values():
                walk(child)
        elif isinstance(node, list):
            for child in node:
                walk(child)

    walk(value)
    return found


def run_model(binary: Path, project: Path, trace: Optional[Path]):
    env = os.environ.copy()
    env["PATH"] = ""
    env["DUI_CHROMIUM"] = "/absent"
    if trace is not None:
        env["DUI_SPECIFICITY_TRACE"] = str(trace)
        trace.write_text("")
    started = time.monotonic()
    try:
        completed = subprocess.run(
            [str(binary), "model", str(project), "App.tsx", "--built-css", "built.css"],
            cwd=project,
            env=env,
            capture_output=True,
            timeout=120,
        )
    except subprocess.TimeoutExpired as error:
        return {
            "ok": False,
            "code": None,
            "timeout": True,
            "seconds": round(time.monotonic() - started, 3),
            "stdoutSha256": None,
            "stdoutBytes": 0,
            "stderr": (error.stderr or b"")[:400].decode("utf-8", "replace"),
            "padding": None,
        }
    stdout = completed.stdout
    return {
        "ok": completed.returncode == 0,
        "code": completed.returncode,
        "timeout": False,
        "seconds": round(time.monotonic() - started, 3),
        "stdoutSha256": sha256(stdout) if completed.returncode == 0 else None,
        "stdoutBytes": len(stdout),
        "stderr": completed.stderr.decode("utf-8", "replace")[:400],
        "padding": padding(stdout) if completed.returncode == 0 else None,
        "stdout": stdout,
    }


def write_project(root: Path, name: str, tsx: str, css: str) -> Path:
    project = root / name
    project.mkdir(parents=True, exist_ok=True)
    (project / "App.tsx").write_text(tsx)
    (project / "built.css").write_text(css)
    return project


def trace_lines(path: Path | None):
    if path is None or not path.exists():
        return []
    lines = path.read_text().splitlines()
    counts = {}
    for line in lines:
        counts[line] = counts.get(line, 0) + 1
    return [{"line": line, "count": count} for line, count in counts.items()]


def main() -> int:
    stock = Path(sys.argv[1])
    candidate = Path(sys.argv[2])
    trace_bin = Path(sys.argv[3]) if len(sys.argv) > 3 and sys.argv[3] else None
    out = Path(sys.argv[4])
    probe_path = Path(sys.argv[5]) if len(sys.argv) > 5 else None
    out.mkdir(parents=True, exist_ok=True)
    work = out / "projects"
    none_count = None
    if probe_path and probe_path.exists():
        probe = json.loads(probe_path.read_text())
        none_count = (probe.get("classStockNone") or {}).get("count")
    cases = [
        (
            "supported-ancestor",
            SECTION,
            "div .card { padding: 8px }\nsection > .card { padding: 12px }\n",
        ),
        (
            "supported-ancestor-tie",
            SECTION,
            "section > .card { padding: 8px }\ndiv .card { padding: 12px }\n",
        ),
        (
            "sibling",
            HOME,
            "#home {padding: 12px} .missing + .card {padding: 8px}\n",
        ),
        (
            "malformed-gtgt",
            HOME,
            "#home {padding: 12px} div>>.card {padding: 8px}\n",
        ),
        (
            "malformed-spaced-gt",
            HOME,
            "#home {padding: 12px}\ndiv > > .card {padding: 8px}\n",
        ),
        (
            "ident-digit-descendant",
            HOME,
            "#home {padding: 12px}\n1div .card {padding: 8px}\n",
        ),
        (
            "ident-double-dash",
            HOME,
            "#home {padding: 12px}\n--card {padding: 8px}\n",
        ),
        (
            "compound-two-classes",
            HOME,
            "#home {padding: 12px}\n.card.card {padding: 8px}\n",
        ),
        (
            "class-saturation",
            CLASS_C_ONLY,
            classes(256) + " { padding: 8px }\n" + classes(255) + " { padding: 12px }\n",
        ),
    ]
    if isinstance(none_count, int) and none_count > 0:
        cases.append(
            (
                "class-overflow",
                CLASS_C,
                "#home {padding: 12px}\n" + classes(none_count) + " {padding: 8px}\n",
            )
        )
    rows = []
    for name, tsx, css in cases:
        project = write_project(work, name, tsx, css)
        stock_run = run_model(stock, project, None)
        candidate_run = run_model(candidate, project, None)
        trace_summary = None
        trace_agrees = None
        if trace_bin is not None and trace_bin.exists():
            trace_path = out / f"{name}.trace"
            traced = run_model(trace_bin, project, trace_path)
            trace_agrees = (
                traced["ok"]
                and candidate_run["ok"]
                and traced["stdoutSha256"] == candidate_run["stdoutSha256"]
            )
            trace_summary = {
                "ok": traced["ok"],
                "code": traced["code"],
                "timeout": traced["timeout"],
                "stdoutSha256": traced["stdoutSha256"],
                "agreesWithCandidate": trace_agrees,
                "lines": trace_lines(trace_path),
            }
            traced.pop("stdout", None)
        for run in (stock_run, candidate_run):
            raw = run.pop("stdout", None)
            if raw and name in {"supported-ancestor", "sibling", "malformed-gtgt", "class-saturation", "class-overflow"}:
                label = "stock" if run is stock_run else "candidate"
                (out / f"{name}.{label}.json").write_bytes(raw)
        rows.append(
            {
                "label": name,
                "cssBytes": len(css.encode()),
                "stock": stock_run,
                "candidate": candidate_run,
                "identical": stock_run.get("stdoutSha256") is not None
                and stock_run.get("stdoutSha256") == candidate_run.get("stdoutSha256"),
                "trace": trace_summary,
            }
        )
        print(
            f"{name} identical={rows[-1]['identical']} stock={stock_run.get('code')} candidate={candidate_run.get('code')}",
            flush=True,
        )
    summary = {"pin": PIN, "cases": rows}
    (out / "models.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(out / "models.json")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
