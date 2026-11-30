#!/bin/sh
# Opt-in GTK 4.24.1 capture runner using the isolated runtime from runtime.sh.
# Does not run on the default dui path and does not modify the host dpkg state.
set -eu
work=$1
root="$work/root"
repo="$work/repo"
probe=experiments/style-wrapper-round2/gtk-flow-inline

node --test "$repo/$probe/lower.test.mjs" "$repo/$probe/score.test.mjs"
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest discover -s "$repo/$probe" -p "*_test.py"

sudo -n mkdir -p "$root/inline-work/$probe" "$root/inline-work/experiments/style-wrapper-round2/gtk-grid-native"
sudo -n cp "$repo/$probe/capture.py" "$repo/$probe/source.ui" "$repo/$probe/authored.json" \
    "$root/inline-work/$probe/"
sudo -n cp "$repo/experiments/style-wrapper-round2/gtk-grid-native/probe.py" \
    "$root/inline-work/experiments/style-wrapper-round2/gtk-grid-native/"

for phase in extract realize; do
    for scale in 1 2; do
        sudo -n unshare --mount --propagation private sh -ec '
          mount -t proc proc "$1/proc"
          mount --rbind /dev "$1/dev"
          chroot "$1" env -i PATH=/usr/sbin:/usr/bin:/sbin:/bin HOME=/tmp LANG=C.UTF-8 \
            GTK_A11Y=none NO_AT_BRIDGE=1 GSK_RENDERER=cairo GDK_BACKEND=x11 GDK_SCALE="$2" \
            xvfb-run -a -s "-screen 0 3600x2100x24" python3 -B "/inline-work/$3/capture.py" "$4" /inline-work/out
        ' sh "$root" "$scale" "$probe" "$phase"
    done
    if [ "$phase" = extract ]; then
        sudo -n chown -R "$(id -u):$(id -g)" "$root/inline-work/out"
        node "$repo/$probe/lower.mjs" "$root/inline-work/out"
    fi
done

sudo -n chown -R "$(id -u):$(id -g)" "$root/inline-work/out"
node "$repo/$probe/score.mjs" "$root/inline-work/out"
