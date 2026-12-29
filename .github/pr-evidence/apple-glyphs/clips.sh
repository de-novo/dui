#!/bin/bash
# Compare the reference, ordinary, grouped and clipped pictures frame by frame.
set -euo pipefail
cd .github/pr-evidence/apple-glyphs
for view in 390x844-1 390x844-2 1440x920-1 1440x920-2; do
  sources=()
  for key in sdk normal-after group-before group-after clip-sdk clip-before clip-after; do
    sources+=("captures/$view-given-$key.png")
  done
  movie="${view}x.mp4"
  decode=(ffmpeg -v error -threads 2 -filter_threads 1)
  input=(-f image2pipe -framerate 2 -c:v png -i -)
  if [[ ${1:-} == --create ]]; then
    cat "${sources[@]}" | "${decode[@]}" "${input[@]}" -n -an -c:v libx264rgb -crf 0 -pix_fmt rgb24 -g 1 -threads 2 "$movie"
  fi
  source_sha=$(cat "${sources[@]}" | "${decode[@]}" "${input[@]}" -f rawvideo -pix_fmt rgba - | shasum -a 256)
  result_sha=$("${decode[@]}" -i "$movie" -f rawvideo -pix_fmt rgba - | shasum -a 256)
  test "$source_sha" = "$result_sha"
  test "$(ffprobe -v error -select_streams v:0 -show_entries stream=nb_frames,avg_frame_rate -of csv=p=0 "$movie")" = "2/1,7"
  echo "$movie verified all 7 frames"
done
