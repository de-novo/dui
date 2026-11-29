#!/usr/bin/env python3
"""Run the sibling GTK grid probe and record the libraries that process mapped.

Evidence is written only under this directory. The sibling evidence directory is never opened for writing.
"""

import hashlib
import importlib.util
import os
import shutil
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SIBLING = os.path.join(os.path.dirname(HERE), "gtk-grid-native", "probe.py")
EVIDENCE = os.path.join(HERE, "evidence")
NATIVE_EVIDENCE = os.path.realpath(os.path.join(os.path.dirname(HERE), "gtk-grid-native", "evidence"))
VIEWPORTS = (390, 1440)


def load_probe():
    spec = importlib.util.spec_from_file_location("gtk_grid_native_probe", SIBLING)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"cannot load {SIBLING}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def refuse_sibling_write(path):
    real = os.path.realpath(path)
    if real == NATIVE_EVIDENCE or real.startswith(NATIVE_EVIDENCE + os.sep):
        raise RuntimeError(f"refusing to write sibling evidence: {real}")


def linked_runtime():
    rows = []
    seen = set()
    interesting = ("libgtk-4", "libglib-2.0", "libgobject-2.0", "libpango-1.0", "libcairo.so", "libgstreamer")
    try:
        lines = open("/proc/self/maps", encoding="utf-8", errors="replace").read().splitlines()
    except OSError as error:
        return {"error": str(error), "maps": []}
    for line in lines:
        parts = line.split()
        if len(parts) < 6:
            continue
        path = parts[-1]
        if not path.startswith("/") or path in seen:
            continue
        if not any(token in path for token in interesting):
            continue
        seen.add(path)
        try:
            data = open(path, "rb").read()
            stat = os.stat(path)
        except OSError as error:
            rows.append({"path": path, "error": str(error)})
            continue
        rows.append({
            "path": path,
            "sha256": hashlib.sha256(data).hexdigest(),
            "inode": stat.st_ino,
            "size": stat.st_size,
        })
    host_sha = os.environ.get("GTK_PINNED_HOST_GTK_SHA256") or None
    host_path = os.environ.get("GTK_PINNED_HOST_GTK_PATH") or None
    gtk_rows = [row for row in rows if "libgtk-4" in row.get("path", "")]
    differs = bool(gtk_rows) and all(row.get("sha256") and row.get("sha256") != host_sha for row in gtk_rows)
    marker = None
    marker_path = "/etc/gtk-pinned-runtime"
    if os.path.isfile(marker_path):
        marker = open(marker_path, encoding="utf-8").read()
    root = None
    try:
        root = os.readlink("/proc/self/root")
    except OSError:
        root = None
    return {
        "maps": rows,
        "hostGtkPath": host_path,
        "hostGtkSha256": host_sha,
        "loadedGtkDiffersFromHost": differs,
        "processRoot": root,
        "runtimeMarker": marker,
    }


def scale_argument(argv):
    scale = 1
    phase = argv[1] if len(argv) > 1 else "check"
    for index, arg in enumerate(argv):
        if arg == "--scale" and index + 1 < len(argv):
            scale = int(argv[index + 1])
    return phase, scale


def archive_source_pngs(scale):
    source = os.path.join(EVIDENCE, "png")
    for width in VIEWPORTS:
        for suffix in ("", "-repeat"):
            src = os.path.join(source, f"extract-{width}{suffix}.png")
            dest = os.path.join(source, f"source-s{scale}-{width}{suffix}.png")
            if os.path.isfile(src):
                shutil.copyfile(src, dest)


def main():
    refuse_sibling_write(EVIDENCE)
    os.makedirs(EVIDENCE, exist_ok=True)
    phase, scale = scale_argument(sys.argv)
    probe = load_probe()
    probe.EVIDENCE = EVIDENCE
    original_write = probe.write_json

    def write_json(path, value):
        refuse_sibling_write(path)
        if isinstance(value, dict):
            value["linked"] = linked_runtime()
        original_write(path, value)

    probe.write_json = write_json
    placement = os.path.join(EVIDENCE, "native-placement.json")
    saved = open(placement, "rb").read() if phase == "extract" and scale != 1 and os.path.isfile(placement) else None
    code = 0
    try:
        probe.main()
    except SystemExit as exit_status:
        if exit_status.code in (None, 0):
            code = 0
        elif isinstance(exit_status.code, int):
            code = exit_status.code
        else:
            print(exit_status.code, file=sys.stderr)
            code = 1
    if code == 0 and phase == "extract":
        archive_source_pngs(scale)
        if scale == 1 and os.path.isfile(placement):
            shutil.copyfile(placement, os.path.join(EVIDENCE, "native-placement-scale-1.json"))
        elif scale != 1 and os.path.isfile(placement):
            archived = os.path.join(EVIDENCE, f"native-placement-scale-{scale}.json")
            os.replace(placement, archived)
            if saved is not None:
                with open(placement, "wb") as handle:
                    handle.write(saved)
    raise SystemExit(code)


if __name__ == "__main__":
    main()
