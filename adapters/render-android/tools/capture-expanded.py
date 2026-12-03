#!/usr/bin/env python3
"""Capture expanded models in the explicit 390x844-logical Android emulator harness.

The jobs file is a JSON list:
[{"model":"exp.json","component":"...","png":"out.png","frames":"out.frames.json","colorScheme":"dark","layoutTree":"tree.json","diagnostics":"diagnostics.json","glyphCoverageProbe":true}]

This tool never starts an emulator. It uses the one device already exposed through adb,
sets wm size 390x844 and density 160 (so dp == px), and restores the display afterwards.
"""
import argparse
import json
import pathlib
import shutil
import subprocess
import sys
import time

PACKAGE = "sh.dui.render"
ACTIVITY = "sh.dui.render/.MainActivity"


def adb(*args, binary=False):
    return subprocess.run(["adb", *args], stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False)


def adb_text(*args):
    return adb("shell", *args).stdout.decode(errors="replace").strip()


def device_serial():
    result = subprocess.run(["adb", "devices"], stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False)
    lines = [line.split()[0] for line in result.stdout.decode().splitlines()[1:] if line.strip().endswith("\tdevice")]
    emulator = [line for line in lines if line.startswith("emulator-")]
    if len(emulator) != 1:
        raise RuntimeError(f"expected exactly one booted emulator, got {lines}")
    return emulator[0]


def render_jobs(jobs):
    serial = device_serial()
    apk = pathlib.Path(__file__).resolve().parents[1] / "app/build/outputs/apk/debug/dui-render-android-debug.apk"
    if not apk.exists():
        raise RuntimeError(f"debug APK missing: {apk}; run gradle --no-daemon assembleDebug first")
    installed = subprocess.run(["adb", "-s", serial, "install", "-r", str(apk)], stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False)
    if installed.returncode != 0:
        raise RuntimeError(installed.stderr.decode(errors="replace"))

    def shell(*args):
        return subprocess.run(["adb", "-s", serial, "shell", *args], stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False)

    def shell_text(*args):
        return shell(*args).stdout.decode(errors="replace").strip()

    original_size = shell_text("wm", "size")
    original_density = shell_text("wm", "density")
    original_font_scale = shell_text("settings", "get", "system", "font_scale")
    results = []
    try:
        shell("wm", "size", "390x844")
        shell("wm", "density", "160")
        shell("settings", "put", "secure", "immersive_mode_confirmations", "confirmed")
        shell("settings", "put", "global", "window_animation_scale", "0")
        shell("settings", "put", "global", "transition_animation_scale", "0")
        shell("settings", "put", "global", "animator_duration_scale", "0")
        shell("settings", "put", "system", "font_scale", "1.0")
        shell("am", "force-stop", PACKAGE)
        time.sleep(0.5)
        for index, job in enumerate(jobs):
            model = pathlib.Path(job["model"]).resolve()
            remote = f"/data/local/tmp/dui-expanded-{index}.json"
            pushed = subprocess.run(["adb", "-s", serial, "push", str(model), remote], stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False)
            if pushed.returncode != 0:
                raise RuntimeError(pushed.stderr.decode(errors="replace"))
            shell("run-as", PACKAGE, "rm", "-f", "files/render-ready", "files/render-ready.json", "files/frames.json")
            layout_remote = None
            if job.get("layoutTree"):
                layout_remote = f"/data/local/tmp/dui-expanded-{index}.layout.json"
                pushed_layout = subprocess.run(["adb", "-s", serial, "push", str(pathlib.Path(job["layoutTree"]).resolve()), layout_remote], stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False)
                if pushed_layout.returncode != 0:
                    raise RuntimeError(pushed_layout.stderr.decode(errors="replace"))
            component = job.get("component", "")
            launch = [
                "am", "start", "-W", "-n", ACTIVITY,
                "--es", "model", remote,
                "--es", "component", component,
                "--ez", "triggerActive", "true",
                "--ef", "motionTimeMs", "200",
                "--ef", "motionProgress", "0.5",
                "--es", "viewportWidth", "390",
                "--es", "viewportHeight", "844",
                "--es", "frameExport", "true",
                "--es", "unresolvedLabels", "true" if job.get("unresolvedLabels", True) else "false",
            ]
            if job.get("colorScheme") in ("light", "dark"):
                launch.extend(["--es", "colorScheme", job["colorScheme"]])
            if layout_remote is not None:
                launch.extend(["--es", "layoutTree", layout_remote])
            if job.get("glyphCoverageProbe"):
                launch.extend(["--es", "glyphCoverageProbe", "true"])
            started = shell(*launch)
            if started.returncode != 0:
                raise RuntimeError(started.stderr.decode(errors="replace"))
            ready = False
            deadline = time.time() + 30
            while time.time() < deadline:
                if shell_text("run-as", PACKAGE, "cat", "files/render-ready") == component:
                    ready = True
                    break
                time.sleep(0.05)
            if not ready:
                raise TimeoutError(f"renderer did not acknowledge {component or model.name}")
            time.sleep(0.15)
            png_out = pathlib.Path(job["png"]).resolve()
            frames_out = pathlib.Path(job["frames"]).resolve()
            png_out.parent.mkdir(parents=True, exist_ok=True)
            frames_out.parent.mkdir(parents=True, exist_ok=True)
            screenshot = subprocess.run(["adb", "-s", serial, "exec-out", "screencap", "-p"], stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False)
            if screenshot.returncode != 0 or not screenshot.stdout:
                raise RuntimeError(screenshot.stderr.decode(errors="replace") or "empty screencap")
            png_out.write_bytes(screenshot.stdout)
            frames = shell("run-as", PACKAGE, "cat", "files/frames.json")
            if frames.returncode != 0 or not frames.stdout:
                raise RuntimeError("frame export was not written")
            frames_out.write_bytes(frames.stdout)
            diagnostics_out = job.get("diagnostics")
            if diagnostics_out:
                diagnostics_path = pathlib.Path(diagnostics_out).resolve()
                diagnostics_path.parent.mkdir(parents=True, exist_ok=True)
                ready_json = shell("run-as", PACKAGE, "cat", "files/render-ready.json")
                if ready_json.returncode != 0 or not ready_json.stdout:
                    raise RuntimeError("render diagnostics were not written")
                diagnostics_path.write_bytes(ready_json.stdout)
            results.append({
                "cell": job.get("name", component or model.name),
                "png": str(png_out),
                "frames": str(frames_out),
                "device": "Android emulator 390x844 logical px, wm density 160 (dp == px)",
            })
    finally:
        shell("wm", "size", "reset")
        shell("wm", "density", "reset")
        if original_font_scale and original_font_scale != "null":
            shell("settings", "put", "system", "font_scale", original_font_scale)
        shell("am", "force-stop", PACKAGE)
    return results


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("jobs")
    args = parser.parse_args()
    jobs = json.loads(pathlib.Path(args.jobs).read_text())
    print(json.dumps(render_jobs(jobs), indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
