"""Compare the frozen converter and this revision with one draw-models host."""
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys

proof = Path(__file__).resolve().parent.parent / "ios-shadow-contracts"
sys.path.insert(0, str(proof))
from sheets import SCREENS, model, raw, run, scene


def replay(root, frozen, out):
    jobs = []
    checks = []
    for w, h in SCREENS:
        size = f"{w}x{h}"
        source, nodes, groups = scene(w, h)
        assert source == (proof/size/"facts.json").read_bytes()
        omit = [[f for f in row if not f["path"].endswith((".opacity", "shadowOpacity"))] for row in groups]
        for phase, batch in [("after", groups), ("omit", omit)]:
            paths = []
            for name, repo in [("frozen", frozen), ("current", root)]:
                result = run(repo, repo/"target", raw(batch))
                assert not any(r["unresolvedStyle"] for r in result)
                path = out/f"{size}-{phase}-{name}.json"
                path.write_bytes(raw(model(source, nodes, result)))
                paths.append(path)
                jobs.append(f"{path}\t{path.with_suffix('.png')}\t{w}\t{h}\n")
            a, b = paths
            assert a.read_bytes() == b.read_bytes()
            assert f"{sha256(a.read_bytes()).hexdigest()}  {size}/{phase}.json" in (proof/"replay.sha256").read_text()
            checks.append((a.with_suffix(".png"), b.with_suffix(".png"), proof/size/(phase+".png")))
    batch = out/"draw.tsv"
    batch.write_text("".join(jobs))
    subprocess.run([root/"target/debug/draw-models", batch], check=True,
                   env=dict(os.environ, DUI_DRAW_BOXES="1", DUI_DRAW_RGBA="1"))
    for a, b, ref in checks:
        for path in [a, b]:
            report = json.loads(path.with_suffix(".png.json").read_bytes())
            assert not report["unresolved"] and not report["unrenderable"]
        pixels = a.with_suffix(".png.rgba").read_bytes()
        assert pixels and pixels == b.with_suffix(".png.rgba").read_bytes()
        assert a.read_bytes() == b.read_bytes() == ref.read_bytes()
        print(ref.parent.name, ref.name, len(pixels)//4, "identical pixels", sha256(b.read_bytes()).hexdigest())


if __name__ == "__main__":
    replay(*map(Path, sys.argv[1:]))
