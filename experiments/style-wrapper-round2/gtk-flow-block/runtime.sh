#!/bin/sh
# Run under sudo in a private mount namespace on Ubuntu x86_64.
set -eu
work=$1
root="$work/root"
mkdir -p "$work/apt/lists/partial" "$work/apt/cache/archives/partial" "$root"
mirror=https://archive.ubuntu.com/ubuntu
key=/usr/share/keyrings/ubuntu-archive-keyring.gpg
echo "deb [signed-by=$key] $mirror stonking main universe" > "$work/sources.list"
apt_isolated() {
    apt-get -o "Dir::Etc::sourcelist=$work/sources.list" -o Dir::Etc::sourceparts=- \
      -o "Dir::State::lists=$work/apt/lists" -o "Dir::Cache=$work/apt/cache" "$@"
}
apt_isolated update
cd "$work"
apt_isolated download debootstrap
dpkg-deb -x ./debootstrap_*.deb bootstrap
DEBOOTSTRAP_DIR="$work/bootstrap/usr/share/debootstrap" "$work/bootstrap/usr/sbin/debootstrap" \
    --keyring="$key" --variant=minbase --components=main,universe stonking "$root" "$mirror"
cp -L /etc/resolv.conf "$root/etc/resolv.conf"
echo "deb $mirror stonking main universe" > "$root/etc/apt/sources.list"
mount -t proc proc "$root/proc"
mount --rbind /dev "$root/dev"
chroot "$root" apt-get update
DEBIAN_FRONTEND=noninteractive chroot "$root" apt-get install -y --no-install-recommends \
    libgtk-4-1=4.24.1+ds-1 gir1.2-gtk-4.0=4.24.1+ds-1 python3-gi xvfb xauth
