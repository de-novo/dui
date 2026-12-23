#!/bin/sh
# Unpacks a named Ubuntu release with GTK 4, libadwaita and Xvfb into a folder, on a Linux
# machine with apt. The machine itself keeps its own packages.
#   setup.sh ROOT          DUI_GTK_SUITE names another release; ROOT must allow device files
set -eu
root=$1 suite=${DUI_GTK_SUITE:-stonking} mirror=http://archive.ubuntu.com/ubuntu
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
