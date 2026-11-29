#!/bin/bash
# Record the GTK runtime and available build dependencies.
set -eu
DIR=$(cd "$(dirname "$0")" && pwd)
EVIDENCE="$DIR/evidence"
mkdir -p "$EVIDENCE"
{
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "uname=$(uname -a)"
  if [[ -f /etc/os-release ]]; then
    # shellcheck disable=SC1091
    . /etc/os-release
    echo "os=${PRETTY_NAME:-unknown}"
    echo "codename=${VERSION_CODENAME:-unknown}"
  fi
  echo "id=$(id -u)"
  echo "gcc=$(gcc --version 2>/dev/null | head -1 || true)"
  echo "meson=$(meson --version 2>/dev/null || true)"
  echo "pkg-config-gtk=$(pkg-config --modversion gtk4 2>/dev/null || true)"
  echo "pkg-config-glib=$(pkg-config --modversion glib-2.0 2>/dev/null || true)"
  echo "pkg-config-pango=$(pkg-config --modversion pango 2>/dev/null || true)"
  echo "pkg-config-cairo=$(pkg-config --modversion cairo 2>/dev/null || true)"
  for package in gobject-introspection-1.0 wayland-protocols gstreamer-1.0; do
    echo "pkg-config-${package}=$(pkg-config --modversion "$package" 2>/dev/null || true)"
  done
  echo "node=$(node --version 2>/dev/null || true)"
  echo "python=$(python3 --version 2>/dev/null || true)"
  echo "xvfb=$(command -v xvfb-run || true)"
  echo "flatpak=$(command -v flatpak || true)"
} > "$EVIDENCE/prepare-host.txt"

python3 -c 'import gi; gi.require_version("Gtk","4.0"); from gi.repository import Gtk' 2>"$EVIDENCE/gtk-import-error.txt"
python3 "$DIR/probe.py" check
python3 - <<'PY' "$EVIDENCE"
import json, os, sys
evidence = sys.argv[1]
library_path = os.path.join(evidence, "library.json")
library = {}
if os.path.exists(library_path):
    library = json.load(open(library_path))
host = open(os.path.join(evidence, "prepare-host.txt"), encoding="utf-8").read()
def grab(prefix):
    for line in host.splitlines():
        if line.startswith(prefix):
            return line.split("=", 1)[1].strip() or None
    return None
cairo = grab("pkg-config-cairo")
try:
    import ctypes
    libcairo = ctypes.CDLL("libcairo.so.2")
    libcairo.cairo_version_string.restype = ctypes.c_char_p
    cairo = libcairo.cairo_version_string().decode()
except Exception:
    pass
installed = {
    "gtk4": (library.get("gtk") or {}).get("version") or grab("pkg-config-gtk"),
    "glib-2.0": library.get("glib-2.0") or grab("pkg-config-glib"),
    "pango": library.get("pango") or grab("pkg-config-pango"),
    "cairo": cairo,
    "meson": grab("meson"),
    "gobject-introspection-1.0": grab("pkg-config-gobject-introspection-1.0"),
    "wayland-protocols": grab("pkg-config-wayland-protocols"),
    "gstreamer-1.0": grab("pkg-config-gstreamer-1.0"),
}
json.dump({"installed": installed, "library": library}, open(os.path.join(evidence, "versions.json"), "w"), indent=2)
print(json.dumps(installed))
PY
node "$DIR/gate.mjs" "$EVIDENCE/versions.json" > "$EVIDENCE/pinned-gate.json"
echo "prepare-done"
