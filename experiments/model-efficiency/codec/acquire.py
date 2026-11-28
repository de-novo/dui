"""Map pristine + one real edited source per disposable app fixture, restoring the source afterward."""
from pathlib import Path
import argparse
import hashlib
import json
import subprocess
import time

parser = argparse.ArgumentParser()
parser.add_argument("binary", type=Path)
parser.add_argument("fixtures", type=Path)
parser.add_argument("out", type=Path)
parser.add_argument("app", choices=["dui-site","astro-paper","shadcn-admin","shadcn-store"])
args = parser.parse_args()
out = args.out.resolve()
out.mkdir(exist_ok=True, parents=True)
root = (args.fixtures / args.app).resolve()
binary = args.binary.resolve()
edits = {
    "dui-site": ("index.html", "Make the code the single", "Make the code the Single"),
    "shadcn-admin": ("src/features/errors/forbidden.tsx", "Access Forbidden", "Access forbidden"),
    "astro-paper": ("src/pages/index.astro", "Mingalaba", "MingalabA"),
    "shadcn-store": ("app/errors/forbidden/page.tsx", 'title="No access"', 'title="No Access"'),
}
relative, old, new = edits[args.app]
path = root / relative
original = path.read_bytes()
assert original.count(old.encode()) == 1 and len(old.encode()) == len(new.encode())
report = {"app": args.app, "source": relative, "before": old, "after": new}
def timed(command, step):
    usage = out / (args.app + ".usage")
    tic = time.perf_counter()
    proc = subprocess.run(["/usr/bin/time", "-f", "%M", "-o", str(usage), *command],
                          cwd=root, capture_output=True)
    elapsed = time.perf_counter() - tic
    if proc.returncode:
        raise RuntimeError((proc.stderr + proc.stdout)[-2000:].decode(errors="replace"))
    report[step] = {"wallMs": round(elapsed*1000,3), "maxRssKiB": int(usage.read_text().strip())}
    return proc.stdout
def snapshot(step, suffix):
    payload=json.loads(timed([str(binary), "map", str(root)], step))
    archive=Path(payload["output"])
    data=(archive / "source-model.json").read_bytes()
    model=json.loads(data)
    report[step].update(archive=str(archive), bytes=len(data),sha256=hashlib.sha256(data).hexdigest(),
                        screens=len(model["screens"]), components=len(model["components"]))
    (out / (args.app+suffix+".json")).write_bytes(data)
try:
    snapshot("initialMap","")
    path.write_bytes(original.replace(old.encode(),new.encode()))
    if args.app=="astro-paper":
        timed(["pnpm","exec","astro","build"], "upstreamRebuild")
    snapshot("editedMap",".after")
finally:
    path.write_bytes(original)
    if args.app=="astro-paper":
        timed(["pnpm","exec","astro","build"], "upstreamRestore")
    (out / (args.app+".runs.json")).write_text(json.dumps(report, indent=2)+"\n")
