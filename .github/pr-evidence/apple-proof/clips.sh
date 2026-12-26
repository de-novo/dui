#!/bin/bash
# The SDK and model take turns at native resolution. Verify every decoded frame.
set -euo pipefail
cd .github/pr-evidence/apple-proof
tmp=$(mktemp -d "${TMPDIR:-/tmp}/apple-clips.XXXXXXXX")
trap 'rm -rf "$tmp"' EXIT
for view in 390x844-1 390x844-2 1440x920-1 1440x920-2; do
  sources=()
  for group in sizes depth tiles; do
    form=inherit
    if [[ $group == tiles ]]; then form=length-ch; fi
    sources+=("captures/$view-$group-omitted.png")
    for variant in given other; do
      sources+=("captures/$view-$group-$variant.png" "captures/$view-$group-$variant-$form.png")
    done
  done
  sources+=("captures/$view-omitted.png")
  for mode in plus-darker xor; do
    sources+=("captures/$view-$mode.png" "captures/$view-$mode-gpui.png")
  done
  movie="${view}x.mp4"
  decode=(ffmpeg -v error -threads 2 -filter_threads 1)
  cat "${sources[@]}" > "$tmp/input"
  input=(-f image2pipe -framerate 2 -c:v png -i "$tmp/input")
  if [[ ${1:-} == --create ]]; then
    "${decode[@]}" "${input[@]}" -n -an -c:v libx264rgb -crf 0 -pix_fmt rgb24 -g 1 -threads 2 "$movie"
  fi
  "${decode[@]}" "${input[@]}" -f rawvideo -pix_fmt rgba - > "$tmp/frames"
  "${decode[@]}" -i "$movie" -f rawvideo -pix_fmt rgba - | cmp "$tmp/frames" -
  test "$(ffprobe -v error -select_streams v:0 -show_entries stream=nb_frames,avg_frame_rate -of csv=p=0 "$movie")" = "2/1,20"
  echo "$movie verified all 20 frames"
done
