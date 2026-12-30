set -eu
cat > grid.html <<'HTML'
<!doctype html><body><script>
let results=[]
for(let style of ["place-items:center","align-items:center;justify-content:center","align-items:center","justify-items:center","align-content:center","justify-content:center"]){
let box=document.createElement("div")
box.style.cssText="width:100px;height:40px;display:grid;font:10px/20px monospace;"+style
box.textContent="aa"
document.body.append(box)
let r=document.createRange()
r.selectNodeContents(box)
let t=r.getBoundingClientRect(), b=box.getBoundingClientRect()
results.push([style,t.left-b.left,t.top-b.top,t.width,t.height])
}
document.body.textContent=JSON.stringify(results)
</script>
HTML
google-chrome --headless --disable-gpu --dump-dom "file://$PWD/grid.html" > "$OUT/chrome.txt"
p=crates/dui-layout/src/engine/tree_build/leaf.rs
cp "$p" fixed.rs
git show 25d12a21e9da425853418a2bae209e7620eccf99:"$p" > "$p" || curl -fsSL "https://raw.githubusercontent.com/de-novo/dui/25d12a21e9da425853418a2bae209e7620eccf99/$p" -o "$p"
cargo test --locked -p dui-layout --lib a_grid_places_its_only_text_item > "$OUT/before.txt" 2>&1 && exit 1
grep 'a_grid_places_its_only_text_item .*FAILED' "$OUT/before.txt"
mv fixed.rs "$p"
cargo test --locked -p dui-layout > "$OUT/after.txt" 2>&1
