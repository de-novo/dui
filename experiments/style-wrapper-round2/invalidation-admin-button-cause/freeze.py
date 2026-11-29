#!/usr/bin/env python3
"""Freeze one /403 edit on a scratch copy and stage the neutral computation.

Runs on the measurement host. Does not time a cohort, open a port, or write
the donor fixture.
"""

import gzip
import hashlib
import json
import os
import shutil
import subprocess
from pathlib import Path

import cause


DONOR = Path(os.environ.get("ADMIN_DONOR", "/home/user/h3-invalidation-workloads/fixtures/shadcn-admin"))
BINARY = Path(os.environ.get("ADMIN_BINARY", "/home/user/h3-invalidation-paired/target/release/dui"))
ROOT = Path(os.environ.get("ADMIN_OUT", "/home/user/h3-invalidation-admin-button-cause"))
EXPECTED_BINARY = "4917d1acd5f6ddb0148f1838c898a4d2414748df5e6a7418021771e9088efc6c"
EXPECTED_REVISION = "e16c87f213a5ba5e45964e9b67c792105ec74d26"
EXPECTED_FORBIDDEN = "5451c13f3f0bcdcbfb70283bde8daa1032670d402263ec1bb884c681702bdd3e"
HISTORICAL_BEFORE = "1a208fd2e6c4b660d61c85bb7fbc4796151f6f6bf97025c9d84849e56835ceb4"
HISTORICAL_AFTER = "707a6399749af0b3d77e0a0c57a49dc944b38714e7f2206031b788e3fabb654c"
NEEDLE = ">Access Forbidden<"
REPLACEMENT = ">Trace 1440 01<"
RELATIVE = "src/features/errors/forbidden.tsx"


def sha256(path):
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def run(cmd, **kwargs):
    completed = subprocess.run(cmd, check=True, text=True, stdout=subprocess.PIPE, **kwargs)
    return completed.stdout


def canonical_hash(path):
    script = r"""
const fs = require("fs");
const crypto = require("crypto");
const model = JSON.parse(fs.readFileSync(process.argv[1], "utf8"));
function strip(value) {
  if (Array.isArray(value)) return value.map(strip);
  if (value && typeof value === "object") {
    const out = {};
    for (const key of Object.keys(value)) {
      const next = strip(value[key]);
      const emptyObject = next && typeof next === "object" && !Array.isArray(next) && Object.keys(next).length === 0;
      if (next == null || (Array.isArray(next) && next.length === 0) || emptyObject) continue;
      out[key] = next;
    }
    return out;
  }
  return value;
}
function canon(value) {
  if (Array.isArray(value)) return value.map(canon);
  if (value && typeof value === "object") {
    return Object.fromEntries(Object.keys(value).sort().map((key) => [key, canon(value[key])]));
  }
  return value;
}
const text = JSON.stringify(canon(strip(model)));
process.stdout.write(crypto.createHash("sha256").update(text).digest("hex"));
"""
    return subprocess.run(
        ["node", "-e", script, str(path)],
        check=True,
        text=True,
        stdout=subprocess.PIPE,
    ).stdout


def extract(project, destination):
    env = os.environ.copy()
    env["HOME"] = str(ROOT / "home")
    env["DUI_CHROMIUM"] = "/unavailable"
    stdout = subprocess.run(
        [str(BINARY), "model", str(project), "src/main.tsx"],
        check=True,
        env=env,
        stdout=subprocess.PIPE,
    ).stdout
    destination.write_bytes(stdout)
    return stdout


def copy_fixture_stream(donor, project):
    if project.exists():
        shutil.rmtree(project)
    project.mkdir(parents=True)
    producer = subprocess.Popen(
        ["tar", "-C", str(donor), "--exclude", "node_modules", "-cf", "-", "."],
        stdout=subprocess.PIPE,
    )
    consumer = subprocess.Popen(["tar", "-C", str(project), "-xf", "-"], stdin=producer.stdout)
    producer.stdout.close()
    if consumer.wait() != 0 or producer.wait() != 0:
        raise SystemExit("fixture copy failed")
    node_modules = donor / "node_modules"
    if node_modules.exists():
        (project / "node_modules").symlink_to(node_modules)


def main():
    evidence = ROOT / "evidence"
    evidence.mkdir(parents=True, exist_ok=True)
    (ROOT / "home").mkdir(parents=True, exist_ok=True)
    if not DONOR.is_dir():
        raise SystemExit(f"donor missing: {DONOR}")
    if not BINARY.is_file():
        raise SystemExit(f"binary missing: {BINARY}")
    binary_hash = sha256(BINARY)
    if binary_hash != EXPECTED_BINARY:
        raise SystemExit(f"binary {binary_hash} is not the pinned renderer")
    revision = run(["git", "-C", str(DONOR), "rev-parse", "HEAD"]).strip()
    if revision != EXPECTED_REVISION:
        raise SystemExit(f"donor revision {revision}")
    porcelain = run(["git", "-C", str(DONOR), "status", "--porcelain"])
    forbidden = DONOR / RELATIVE
    before_donor = sha256(forbidden)
    if before_donor != EXPECTED_FORBIDDEN:
        raise SystemExit(f"donor forbidden.tsx {before_donor}")
    project = ROOT / "fixture"
    copy_fixture_stream(DONOR, project)
    target = project / RELATIVE
    original = target.read_bytes()
    if original.decode("utf8").count(NEEDLE) != 1:
        raise SystemExit("scratch needle count is not 1")
    before_path = evidence / "before.json"
    after_path = evidence / "after.json"
    try:
        extract(project, before_path)
        text = original.decode("utf8").replace(NEEDLE, REPLACEMENT, 1)
        target.write_text(text)
        if sha256(forbidden) != before_donor:
            raise SystemExit("donor changed during the edit")
        extract(project, after_path)
    finally:
        target.write_bytes(original)
    after_donor = sha256(forbidden)
    scratch_restored = sha256(target) == before_donor
    if after_donor != before_donor or not scratch_restored:
        raise SystemExit("fixture bytes were not restored")
    before_hash = canonical_hash(before_path)
    after_hash = canonical_hash(after_path)
    before = json.loads(before_path.read_text())
    after = json.loads(after_path.read_text())
    body = cause.report(before, after, [RELATIVE])
    body["host"] = {
        "donor": str(DONOR),
        "scratch": str(project),
        "revision": revision,
        "porcelain": porcelain,
        "binarySha256": binary_hash,
        "forbiddenSha256": before_donor,
        "donorUnchanged": after_donor == before_donor,
        "scratchRestored": scratch_restored,
        "nodeModules": "symlink" if (project / "node_modules").is_symlink() else "absent",
        "canonicalBefore": before_hash,
        "canonicalAfter": after_hash,
        "canonicalBeforeMatches": before_hash == HISTORICAL_BEFORE,
        "canonicalAfterMatches": after_hash == HISTORICAL_AFTER,
        "beforeBytes": before_path.stat().st_size,
        "afterBytes": after_path.stat().st_size,
        "edit": {"file": RELATIVE, "needle": NEEDLE, "replacement": REPLACEMENT},
    }
    report_path = evidence / "report.json"
    report_path.write_text(json.dumps(body, indent=2) + "\n")
    for path in (before_path, after_path):
        with path.open("rb") as source, gzip.open(path.with_suffix(path.suffix + ".gz"), "wb") as sink:
            shutil.copyfileobj(source, sink)
    print(json.dumps({
        "report": str(report_path),
        "insertedBy": body["stages"]["button"]["insertedBy"],
        "agreement": body["agreement"],
        "historical": body["historical"],
        "canonicalBeforeMatches": body["host"]["canonicalBeforeMatches"],
        "canonicalAfterMatches": body["host"]["canonicalAfterMatches"],
        "buttonScreens": body["stages"]["screensDependingOnButton"],
    }, indent=2))


if __name__ == "__main__":
    main()
