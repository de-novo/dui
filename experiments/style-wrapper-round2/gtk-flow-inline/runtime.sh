#!/bin/sh
# Opt-in bootstrap for an isolated Ubuntu 26.10 (GTK 4.24.1) chroot on Ubuntu x86_64.
# Run under sudo in a private mount namespace on an authorized Linux render machine.
set -eu
work=$1
root="$work/root"
# Reuse the signed archive and package pins from the block-flow fixture.
sh "$(dirname "$0")/../gtk-flow-block/runtime.sh" "$work"
DEBIAN_FRONTEND=noninteractive chroot "$root" apt-get install -y --no-install-recommends fonts-dejavu-core x11-apps
{
    echo "suite=stonking"
    chroot "$root" dpkg-query -W -f '${Package} ${Version}\n' \
        libgtk-4-1 gir1.2-gtk-4.0 libglib2.0-0t64 libpango-1.0-0 libcairo2 libc6 fonts-dejavu-core x11-apps
} > "$root/etc/gtk-pinned-runtime"
