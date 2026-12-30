npm run build:native-map 2>&1 | tail -2
# The examples that the Source style workflow tests, with the arguments it gives them.
grep -oE 'cargo test --locked -p dui-check --example [a-zA-Z_-]+( -- --skip [a-z:]+)?' .github/workflows/style.yml | sort -u > "$OUT/list.txt"
code=0
while read -r line; do
  if $line > /tmp/one.txt 2>&1 < /dev/null; then echo "ok   $line"; else echo "RED  $line"; code=1; fi
  cat /tmp/one.txt >> "$OUT/check.txt"
done < "$OUT/list.txt" | tee "$OUT/result.txt"
! grep -q '^RED' "$OUT/result.txt"
