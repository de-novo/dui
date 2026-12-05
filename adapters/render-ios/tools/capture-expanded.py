#!/usr/bin/env python3
"""Capture expanded models in the exact 390x844-logical iOS harness.

The jobs file is a JSON list:
[{"model":"exp.json","component":"...","png":"out.png","frames":"out.frames.json","colorScheme":"dark"}]
"""
import argparse, json, pathlib, shutil, subprocess, sys, time
sys.path.insert(0, str(pathlib.Path(__file__).parent))
import check

def render_jobs(jobs, keep_outputs=True):
    check.compile_app()
    udid, owned, name = check.simulator()
    results=[]
    try:
        check.boot(udid)
        docs = check.install(udid)
        fixtures = docs / "fixtures"
        for index, job in enumerate(jobs):
            model = pathlib.Path(job["model"]).resolve()
            fixture = fixtures / f"expanded-{index}.json"
            shutil.copy2(model, fixture)
            layout_fixture = None
            if "layoutTree" in job:
                layout_fixture = fixtures / f"expanded-{index}.layout.json"
                shutil.copy2(pathlib.Path(job["layoutTree"]).resolve(), layout_fixture)
            for stale in ("ready.json", "frames.json"):
                try: (docs / stale).unlink()
                except FileNotFoundError: pass
            environment = {
                "viewportWidth": 390,
                "viewportHeight": 844,
            }
            if "colorScheme" in job:
                environment["colorScheme"] = job["colorScheme"]
            payload = {
                "cell": job.get("name", f"expanded-{index}"),
                "fixture": fixture.name,
                "nonce": 500000 + index,
                "environment": environment,
                "unresolvedLabels": job.get("unresolvedLabels", True),
                "frameExport": True,
            }
            if layout_fixture is not None:
                payload["layoutTree"] = layout_fixture.name
            if job.get("glyphCoverageProbe"):
                payload["glyphCoverageProbe"] = True
            check.write_atomic(docs / "control.json", json.dumps(payload).encode())
            end = time.time() + 20
            ready = None
            while time.time() < end:
                try:
                    candidate = json.loads((docs / "ready.json").read_text())
                    if candidate.get("nonce") == payload["nonce"]:
                        ready = candidate
                        break
                except Exception:
                    pass
                time.sleep(0.05)
            if ready is None: raise TimeoutError(f"renderer did not acknowledge {payload['cell']}")
            if not ready.get("ok"): raise RuntimeError(f"renderer failed for {payload['cell']}: {ready.get('error')}")
            png_out = pathlib.Path(job["png"]).resolve()
            frames_out = pathlib.Path(job["frames"]).resolve()
            png_out.parent.mkdir(parents=True, exist_ok=True)
            frames_out.parent.mkdir(parents=True, exist_ok=True)
            subprocess.run(["xcrun", "simctl", "io", udid, "screenshot", str(png_out)], check=True, stdout=subprocess.DEVNULL)
            shutil.copy2(docs / "frames.json", frames_out)
            diagnostics_out = job.get("diagnostics")
            if diagnostics_out:
                diagnostics_path = pathlib.Path(diagnostics_out).resolve()
                diagnostics_path.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(docs / "ready.json", diagnostics_path)
            results.append({"cell": payload["cell"], "png": str(png_out), "frames": str(frames_out), "device": "iPhone 14 (390x844 logical, 1170x2532 @3x)"})
    finally:
        subprocess.run(["xcrun","simctl","terminate",udid,check.BUNDLE],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        subprocess.run(["xcrun","simctl","shutdown",udid],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        if owned:
            subprocess.run(["xcrun","simctl","delete",udid],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    return results

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("jobs")
    args=parser.parse_args()
    jobs=json.loads(pathlib.Path(args.jobs).read_text())
    print(json.dumps(render_jobs(jobs), indent=2))
    return 0

if __name__ == "__main__": sys.exit(main())
