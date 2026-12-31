# The notice of the desktop app before and after the change.
export DUI_SKIP_CANVAS=1 CARGO_PROFILE_DEV_DEBUG=0; R=$PWD; mkdir -p $OUT/logs; echo "head $(git rev-parse HEAD)"
(sudo apt-get update && sudo apt-get install -y --no-install-recommends build-essential fonts-dejavu-core pkg-config libfontconfig-dev libwayland-dev libxkbcommon-dev libxcb1-dev libxkbcommon-x11-dev libvulkan1 mesa-vulkan-drivers) > $OUT/logs/apt.log 2>&1
git fetch -q --unshallow origin 2>/dev/null || true; git worktree add -q $HOME/red 098fa496c; r=0
for v in red head; do R1=$R; F=; [ $v = red ] && { R1=$HOME/red; F=a_card_says_that_a_blur; }
(cd $R1/apps/desktop; cargo test --locked --bins --target-dir $HOME/tk $F) > $OUT/logs/desk-$v.log 2>&1 && s=passed || s=failed; echo "desktop $v: $s"; grep -E "FAILED|a_card_says_that|panicked|test result|^error" $OUT/logs/desk-$v.log | head -30; [ $v$s = redpassed -o $v$s = headfailed ] && r=1; date +%T; done; exit $r
