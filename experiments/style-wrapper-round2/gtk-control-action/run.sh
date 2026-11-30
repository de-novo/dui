#!/bin/sh
# Opt-in GTK 4.24.1 capture runner for control.action reusing ../gtk-flow-inline/runtime.sh.
# Does not run on the default dui path and does not modify the host dpkg state.
set -eu
work=$1
out_name=${2:-out}
root="$work/root"
repo="$work/repo"
probe=experiments/style-wrapper-round2/gtk-control-action
out_host="$root/control-action-work/$out_name"
out_chroot="/control-action-work/$out_name"

sudo -n mkdir -p \
    "$root/control-action-work/$probe" \
    "$root/control-action-work/experiments/style-wrapper-round2/gtk-grid-native"
sudo -n cp "$repo/$probe/capture.py" "$repo/$probe/source.ui" "$repo/$probe/authored.json" \
    "$root/control-action-work/$probe/"
sudo -n cp "$repo/experiments/style-wrapper-round2/gtk-grid-native/probe.py" \
    "$root/control-action-work/experiments/style-wrapper-round2/gtk-grid-native/"

for phase in extract realize; do
    for scale in 1 2; do
        sudo -n unshare --mount --propagation private sh -ec '
          mount -t proc proc "$1/proc"
          mount --rbind /dev "$1/dev"
          chroot "$1" env -i PATH=/usr/sbin:/usr/bin:/sbin:/bin HOME=/tmp LANG=C.UTF-8 \
            GTK_A11Y=none NO_AT_BRIDGE=1 GSK_RENDERER=cairo GDK_BACKEND=x11 GDK_SCALE="$2" \
            xvfb-run -a -s "-screen 0 3600x2100x24" python3 -B "/control-action-work/$3/capture.py" \
              "$4" "$5"
        ' sh "$root" "$scale" "$probe" "$phase" "$out_chroot"
    done
    if [ "$phase" = extract ]; then
        sudo -n rm -f "$root/control-action-work/$probe/source.ui"
        sudo -n chown -R "$(id -u):$(id -g)" "$out_host"
        node "$repo/$probe/lower.mjs" "$out_host"
    fi
done

sudo -n chown -R "$(id -u):$(id -g)" "$out_host"
node "$repo/$probe/score.mjs" "$out_host"
node "$repo/$probe/verify-display.mjs" "$out_host"
