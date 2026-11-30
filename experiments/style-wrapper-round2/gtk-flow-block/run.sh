#!/bin/sh
# Run on the host, using the isolated runtime from runtime.sh.
set -eu
work=$1
root="$work/root"
repo="$work/repo"
probe=experiments/style-wrapper-round2/gtk-flow-block
sudo -n mkdir -p "$root/flow-work/$probe" "$root/flow-work/experiments/style-wrapper-round2/gtk-grid-native"
sudo -n cp "$repo/$probe/capture.py" "$repo/$probe/source.ui" "$root/flow-work/$probe/"
sudo -n cp "$repo/experiments/style-wrapper-round2/gtk-grid-native/probe.py" \
    "$root/flow-work/experiments/style-wrapper-round2/gtk-grid-native/"
for phase in extract realize; do
    for scale in 1 2; do
        sudo -n unshare --mount --propagation private sh -ec '
          mount -t proc proc "$1/proc"
          mount --rbind /dev "$1/dev"
          chroot "$1" env GTK_A11Y=none GSK_RENDERER=cairo GDK_BACKEND=x11 GDK_SCALE="$2" \
            xvfb-run -a -s "-screen 0 3600x2100x24" python3 "/flow-work/$3/capture.py" "$4" /flow-work/out
        ' sh "$root" "$scale" "$probe" "$phase"
    done
    if [ "$phase" = extract ]; then
        sudo -n chown -R "$(id -u):$(id -g)" "$root/flow-work/out"
        node "$repo/$probe/lower.mjs" "$root/flow-work/out"
    fi
done
sudo -n chown -R "$(id -u):$(id -g)" "$root/flow-work/out"
node "$repo/$probe/score.mjs" "$root/flow-work/out"
