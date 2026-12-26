#!/bin/bash
# Five full-resolution frames per view. Decode each to RGB and compare every byte.
set -euo pipefail
cd .github/pr-evidence/apple-inheritance
tmp=$(mktemp -d "${TMPDIR:-/tmp}/appkit-clips.XXXXXXXX")
trap 'rm -r "$tmp"' EXIT
for view in 390x844-1 390x844-2 1440x920-1 1440x920-2;do
  sources=("captures/$view-removed.png" "captures/$view-contentResistanceX-given.png"
    "captures/$view-inherit-given.png" "captures/$view-contentResistanceX-other.png"
    "captures/$view-inherit-other.png")
  movie="${view}x.mp4"
  decode=(ffmpeg -v error -threads 2 -filter_threads 1)
  cat "${sources[@]}" > "$tmp/input"
  input=(-f image2pipe -framerate 2 -c:v png -i "$tmp/input")
  if [ "${1:-}" = --create ];then
    "${decode[@]}" "${input[@]}" -n -an -c:v libx264rgb -crf 0 -pix_fmt rgb24 -g 1 -threads 2 "$movie"
  fi
  "${decode[@]}" "${input[@]}" -f rawvideo -pix_fmt rgba - > "$tmp/original"
  "${decode[@]}" -i "$movie" -f rawvideo -pix_fmt rgba - | cmp "$tmp/original" -
  test "$(ffprobe -v error -select_streams v:0 -show_entries stream=nb_frames,avg_frame_rate -of csv=p=0 "$movie")" = "2/1,5"
  echo "$movie verified all five frames"
done
