#!/bin/sh
# Runs the host in the release that setup.sh unpacked, at both scales and in parallel shares.
#   run.sh ROOT OUT [host.py options]      DUI_GTK_THEME=gtk draws without libadwaita
#   DUI_GTK_RUN=answers run.sh ROOT OUT    only answers the questions of answers.py
#   DUI_GTK_RUN=styles run.sh ROOT OUT     only draws the style values of styles.py
#   DUI_GTK_RUN=boxes run.sh ROOT OUT      only measures the box of a missing glyph (boxes.py)
#   DUI_GTK_RUN=marks run.sh ROOT OUT      only measures the marks for characters without ink (marks.py)
#   DUI_GTK_RUN=baselines run.sh ROOT OUT  only draws text with each renderer (baselines.py)
#   DUI_GTK_RUN=options run.sh ROOT OUT    only draws the options of cases_options.py
#   DUI_GTK_RUN=dialogs run.sh ROOT OUT    only draws the pages and cells of cases_dialogs.py
#   DUI_GTK_RUN=models run.sh ROOT OUT     only draws the lists of cases_models.py
#   DUI_GTK_RUN=shown run.sh ROOT OUT      only draws the tooltips, open lists and windows of cases_shown.py
#   DUI_GTK_RUN=desktop run.sh ROOT OUT    only draws the dialogs and controls of cases_desktop.py
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$1 out=$2
shift 2
shares=${DUI_GTK_SHARES:-3} theme=${DUI_GTK_THEME:-libadwaita} run=${DUI_GTK_RUN:-pictures}
sudo rm -rf "$root/host" "$root/out"
sudo cp -r "$here" "$root/host"
mountpoint -q "$root/proc" || sudo mount -t proc proc "$root/proc"
mountpoint -q "$root/dev" || sudo mount --bind /dev "$root/dev"
cat <<'INNER' | sudo tee "$root/host/draw.sh" >/dev/null
set -eu
export HOME=/tmp GDK_BACKEND=x11 GTK_A11Y=none ADW_DISABLE_PORTAL=1 GSETTINGS_BACKEND=memory LANG=C.UTF-8 PYTHONDONTWRITEBYTECODE=1
shares=$1 theme=$2 run=$3
shift 3
if [ "$run" = answers ]; then
  Xvfb :130 -screen 0 1280x1024x24 -nolisten tcp >/dev/null 2>&1 &
  server=$! status=0
  sleep 1
  DISPLAY=:130 python3 /host/answers.py /out "$theme" || status=$?
  kill "$server"
  exit "$status"
fi
if [ "$run" = baselines ]; then
  # Mesa's software drivers stand in for a graphics card.
  DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends libegl1 libgl1 libgles2 libglx-mesa0 libegl-mesa0 libgl1-mesa-dri mesa-vulkan-drivers >/dev/null
  status=0
  for scale in 1 2; do
    Xvfb ":15$scale" -screen 0 2560x2048x24 -nolisten tcp >/dev/null 2>&1 &
    server=$!
    sleep 1
    for renderer in cairo ngl vulkan; do
      GSK_RENDERER=$renderer DISPLAY=":15$scale" GDK_SCALE=$scale timeout 120 python3 /host/baselines.py /out --theme "$theme" --scale "$scale" || { echo "baselines: $renderer at $scale failed"; status=1; }
    done
    kill "$server"
  done
  dpkg-query -W libgtk-4-1 libpango-1.0-0 libcairo2 fonts-adwaita-sans libgl1-mesa-dri mesa-vulkan-drivers > /out/packages.txt
  exit "$status"
fi
if [ "$run" = styles ] || [ "$run" = boxes ] || [ "$run" = marks ]; then
  status=0
  for scale in 1 2; do
    Xvfb ":14$scale" -screen 0 2560x2048x24 -nolisten tcp >/dev/null 2>&1 &
    server=$!
    sleep 1
    DISPLAY=":14$scale" GDK_SCALE=$scale python3 "/host/$run.py" /out --theme "$theme" --scale "$scale" || status=$?
    kill "$server"
  done
  mkdir -p /out/fonts
  # The digits of a missing glyph and the marks can come from any font; its package has its licence.
  if [ "$run" != styles ]; then
    find /usr/share/fonts -type f -name '*.[ot]tf' -exec cp {} /out/fonts/ \;
    mkdir -p /out/licences
    for one in /usr/share/doc/fonts-*/copyright; do cp "$one" "/out/licences/$(basename "$(dirname "$one")").txt"; done
  fi
  find /usr/share/fonts -name 'Adwaita*' -exec cp {} /out/fonts/ \;
  dpkg-query -W libgtk-4-1 libpango-1.0-0 libcairo2 fonts-adwaita-sans > /out/packages.txt
  exit "$status"
fi
pids= status=0
case "$run" in options|dialogs|models|shown|desktop) set -- --list "$run" "$@" ;; esac
for scale in 1 2; do
  for share in $(seq 0 $((shares - 1))); do
    display=$((90 + scale * 10 + share))
    Xvfb ":$display" -screen 0 2560x2048x24 -nolisten tcp >/dev/null 2>&1 &
    server=$!
    (sleep 1; status=0
     DISPLAY=:$display GDK_SCALE=$scale python3 /host/host.py /out --theme "$theme" --scale "$scale" --share "$share/$shares" "$@" || status=$?
     kill "$server"; exit "$status") &
    pids="$pids $!"
  done
done
for pid in $pids; do wait "$pid" || status=$?; done
# The animations run alone, so that every frame comes in time.
if [ "$run" = pictures ]; then
Xvfb :130 -screen 0 1280x1024x24 -nolisten tcp >/dev/null 2>&1 &
server=$!
sleep 1
DISPLAY=:130 python3 /host/motion.py /out "$theme" || status=$?
kill "$server"
fi
mkdir -p /out/fonts
cp /usr/share/fonts/truetype/adwaita*/*.ttf /out/fonts/ 2>/dev/null || find /usr/share/fonts -name 'Adwaita*' -exec cp {} /out/fonts/ \;
dpkg-query -W libgtk-4-1 libadwaita-1-0 libpango-1.0-0 libcairo2 adwaita-icon-theme fonts-adwaita-sans > /out/packages.txt
exit "$status"
INNER
status=0
sudo chroot "$root" sh /host/draw.sh "$shares" "$theme" "$run" "$@" 2>&1 | grep -v 'Gtk-Message\|G[dt]k-WARNING\|MESA-EGL\|fallback .C. locale\|^$' || true
sudo chown -R "$(id -u):$(id -g)" "$root/out"
rm -rf "$out"; mkdir -p "$(dirname "$out")"
cp -r "$root/out" "$out"
