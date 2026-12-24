#!/bin/sh
# Unpacks a named Ubuntu release with GTK 4, libadwaita and Xvfb into a folder, on a Linux
# machine with apt. The machine itself keeps its own packages.
#   setup.sh ROOT          DUI_GTK_SUITE names another release; ROOT must allow device files
set -eu
root=$1 suite=${DUI_GTK_SUITE:-stonking}
# The archive and copies of it: the fastest one now is used. debootstrap and apt check its signature.
mirrors="http://archive.ubuntu.com/ubuntu http://mirrors.edge.kernel.org/ubuntu http://azure.archive.ubuntu.com/ubuntu http://mirrors.mit.edu/ubuntu"
probe="dists/$suite/main/binary-$(dpkg --print-architecture)/Packages.xz"
mirror=$(for one in $mirrors; do
  speed=$(curl -sfL -o /dev/null --max-time 6 -w '%{speed_download}' "$one/$probe") || test "${speed%%.*}" -gt 0 || continue
  echo "${speed%%.*} $one"
done | sort -rn | head -n 1 | cut -d ' ' -f 2)
mirror=${mirror:-http://archive.ubuntu.com/ubuntu}
echo "mirror $mirror"
packages="gir1.2-gtk-4.0 gir1.2-adw-1 python3-gi adwaita-icon-theme fonts-adwaita-sans gsettings-desktop-schemas xvfb"
# debootstrap is a script; it runs from its unpacked package, so nothing is installed.
tools=$(mktemp -d)
(cd "$tools" && apt-get download -qq debootstrap && dpkg-deb -x debootstrap_*.deb .)
# It describes every Ubuntu release since gutsy with one file.
sudo env DEBOOTSTRAP_DIR="$tools/usr/share/debootstrap" sh "$tools/usr/sbin/debootstrap" \
  --variant=minbase --components=main,universe \
  "$suite" "$root" "$mirror" "$tools/usr/share/debootstrap/scripts/gutsy" 2>&1 | sudo tee "$root.log" >/dev/null
# The base holds little; apt then fetches the toolkit in one go, which debootstrap would do
# one package at a time.
sudo chroot "$root" sh -c "apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends $packages" 2>&1 | sudo tee -a "$root.log" >/dev/null
test -x "$root/usr/bin/Xvfb" || { tail -n 20 "$root.log"; exit 1; }
