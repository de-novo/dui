#!/bin/sh
# Installs GTK 4 and libadwaita in a Fedora container and runs the host at both scales.
#   run.sh OUT [host.py options]      started by scripts/platforms/gtk-host/container.sh
set -eu
here=$(dirname "$0") out=$1
shift
dnf install -y -q --setopt=install_weak_deps=False \
  gtk4 libadwaita python3-gobject adwaita-icon-theme adwaita-sans-fonts adwaita-mono-fonts \
  xorg-x11-server-Xvfb dbus-daemon >/dev/null 2>&1
export GDK_BACKEND=x11 GTK_A11Y=none LANG=C.UTF-8 LIBGL_ALWAYS_SOFTWARE=1 PYTHONDONTWRITEBYTECODE=1
status=0
for scale in 1 2; do
  GDK_SCALE=$scale xvfb-run -a -s "-screen 0 2560x2048x24" python3 "$here/host.py" "$out" --scale "$scale" "$@" || status=$?
done
mkdir -p "$out/fonts"
rpm -ql adwaita-sans-fonts adwaita-mono-fonts | grep '\.ttf$' | xargs -I{} cp {} "$out/fonts/"
rpm -q gtk4 libadwaita pango cairo adwaita-icon-theme adwaita-sans-fonts > "$out/packages.txt"
exit $status
