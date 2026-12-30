# Are the generated files of these four commits what their sources give?
cargo install --locked wasm-bindgen-cli --version 0.2.130
bad=0
for sha in 8aefd65230ef49d2f2fa37fbac3212fca38c1ad4 fc9822c6afb5fd036853385929949a8bd1117900 58345c9092a33f7e38ca27ae984ea4f985fd75a5 9f5eb0a814972c213184c7379b54e1878b28716b; do
  git checkout -q -f --detach "$sha"; git log -1 --format='== %h %s'
  for run in "worker-rules" "page-objects" "page-objects -- --test"; do
    find adapters tools crates -name '*.rs' -exec touch {} +
    if cargo run --locked -p dui-check --example $run > "$OUT/last.log" 2>&1; then echo "ok: $run"; else echo "FAILED: $run"; tail -n 20 "$OUT/last.log"; bad=1; fi
  done
  git status --short
done
exit $bad
