set -euo pipefail
test "$(git rev-parse HEAD)" = 7422d7bff8a7785e55898087f3a1fa817991aa05
export DUI_CHROME="$(command -v google-chrome)"
"$DUI_CHROME" --version
sudo apt-get install -y -q --no-install-recommends fonts-liberation mesa-vulkan-drivers
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target
cargo build --locked --release -p dui-check --example gpui-pictures
work=$(mktemp -d "$RUNNER_TEMP/restored.XXXXXX")
args=()
while IFS= read -r cell; do args+=(--cell "$cell"); done <<'CELLS'
style.display=math
style.display=block math
style.fontSize=math
style.textTransform=math-auto
style.wrapShapeMargin=length:px
style.wrapShapeMargin=length:rem
style.wrapShapeMargin=length:em
style.wrapShapeMargin=length:ch
style.wrapShapeMargin=length:ex
style.wrapShapeMargin=length:cap
style.wrapShapeMargin=length:ic
style.wrapShapeMargin=length:lh
style.wrapShapeMargin=length:rlh
style.wrapShapeMargin=length:rex
style.wrapShapeMargin=length:rch
style.wrapShapeMargin=length:rcap
style.wrapShapeMargin=length:ric
style.wrapShapeMargin=length:percent
style.wrapShapeMargin=length:pt
style.wrapShapeMargin=length:dp
style.wrapShapeMargin=length:vw
style.wrapShapeMargin=length:vh
style.wrapShapeMargin=length:svw
style.wrapShapeMargin=length:svh
style.wrapShapeMargin=length:lvw
style.wrapShapeMargin=length:lvh
style.wrapShapeMargin=length:dvw
style.wrapShapeMargin=length:dvh
style.wrapShapeMargin=length:vmin
style.wrapShapeMargin=length:vmax
style.wrapShapeMargin=length:cqw
style.wrapShapeMargin=length:cqh
style.wrapShapeMargin=length:cqi
style.wrapShapeMargin=length:cqb
style.wrapShapeMargin=length:cqmin
style.wrapShapeMargin=length:cqmax
style.wrapShapeMargin=length:sp
style.wrapShapeMargin=clamp
style.wrapShapeMargin=inherit
style.wrapShapeMargin=token
style.wrapShapeMargin=unresolved
style.wrapShapeImageThreshold=number
style.wrapShapeImageThreshold=inherit
style.wrapShapeImageThreshold=token
style.wrapShapeImageThreshold=unresolved
style.wrapShape=clipShape
style.wrapShape=clipShape:inset
style.wrapShape=clipShape:xywh
style.wrapShape=clipShape:rect
style.wrapShape=clipShape:circle
style.wrapShape=clipShape:ellipse
style.wrapShape=clipShape:polygon
style.wrapShape=clipShape:box
style.wrapShape=image:linearGradient
style.wrapShape=image:radialGradient
style.wrapShape=image:conicGradient
style.wrapShape=image:url
style.wrapShape=none
style.wrapShape=inherit
style.wrapShape=token
style.wrapShape=unresolved
style.mathStyle=normal
style.mathStyle=compact
style.mathStyle=inherit
style.mathStyle=token
style.mathStyle=unresolved
style.mathShift=normal
style.mathShift=compact
style.mathShift=inherit
style.mathShift=token
style.mathShift=unresolved
style.mathDepth=number
style.mathDepth=auto-add
style.mathDepth=inherit
style.mathDepth=token
style.mathDepth=unresolved
CELLS
test "${#args[@]}" = 152
status=0
target/release/examples/gpui-pictures cells --out "$work" "${args[@]}" > "$work/check.log" 2>&1 || status=$?
if test -f "$work/rows.json"; then
  jq -r '.[] | select(.control == false) | [.cell,.file,.pixels,.shown,.effect,.without,(.faults | length)] | @tsv' "$work/rows.json"
  jq -e '[.[] | select(.control == false) | .cell] | unique | length == 76' "$work/rows.json"
  jq 'map_values(length)' "$work/table.json"
else
  echo 'No cell results produced'
  exit 1
fi
exit "$status"
