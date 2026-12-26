#!/bin/bash
# The SDK and model take turns at native resolution. Verify every decoded frame.
set -euo pipefail
cd .github/pr-evidence/apple-safe
tmp=$(mktemp -d "${TMPDIR:-/tmp}/apple-clips.XXXXXXXX")
trap 'rm -rf "$tmp"' EXIT
for view in 390x844-1 390x844-2 1440x920-1 1440x920-2; do
  sources=()
  if [[ ${1:-} == --edges ]]; then
    for dir in ltr rtl; do
      sources+=("captures/$view-$dir-safe-omitted.png")
      for edge in start end; do
        sources+=("before/$view-$dir-$edge.png" "captures/$view-$dir-safe-$edge.png" "after/$view-$dir-$edge.png")
      done
    done
    movie="after/${view}x.mp4"
    frames=14
  else
    for dir in ltr rtl; do
      stem="captures/$view-$dir"
      sources+=("$stem-safe-omitted.png")
      for edge in top bottom; do
        sources+=("$stem-safe-$edge.png" "$stem-safe-$edge-gpui.png")
      done
      sources+=("$stem-place-omitted.png")
      for edge in start end; do
        sources+=("$stem-place-$edge.png" "$stem-place-$edge-gpui.png")
      done
      sources+=("$stem-Left-omitted.png")
      for amount in given other; do
        sources+=("$stem-Left-$amount.png" "$stem-Left-$amount-ch.png")
      done
    done
    for edge in start end; do
      sources+=("$stem-safe-$edge.png" "$stem-safe-$edge-gpui.png")
    done
    movie="${view}x.mp4"
    frames=34
  fi
  decode=(ffmpeg -v error -threads 2 -filter_threads 1)
  cat "${sources[@]}" > "$tmp/input"
  input=(-f image2pipe -framerate 2 -c:v png -i "$tmp/input")
  if [[ ${!#} == --create ]]; then
    "${decode[@]}" "${input[@]}" -n -an -c:v libx264rgb -crf 0 -pix_fmt rgb24 -g 1 -threads 2 "$movie"
  fi
  "${decode[@]}" "${input[@]}" -f rawvideo -pix_fmt rgba - > "$tmp/frames"
  "${decode[@]}" -i "$movie" -f rawvideo -pix_fmt rgba - | cmp "$tmp/frames" -
  test "$(ffprobe -v error -select_streams v:0 -show_entries stream=nb_frames,avg_frame_rate -of csv=p=0 "$movie")" = "2/1,$frames"
  echo "$movie verified all $frames frames"
done
