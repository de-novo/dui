set +e; set -uo pipefail; rc=0; U=https://github.com/de-novo/dui.git
for c in e98cf35b27373872a3ee0f0a478be877d29a9fe1 c252fd1206a2eeb2acbf57dcc9b4fd463161c37a; do git fetch -q --depth=1 $U $c && git checkout -q -f --detach FETCH_HEAD || exit 1; echo "== $c"
cargo test --locked -p dui --test followed_page --no-run > "$OUT/build-$c.txt" 2>&1 || { tail -30 "$OUT/build-$c.txt"; exit 1; }
B=$(command grep -oE "\([^()]*followed_page-[0-9a-f]+\)" "$OUT/build-$c.txt" | tail -1 | tr -d '()'); case "$B" in /*) ;; *) B=$PWD/$B;; esac; [ -f "$B" ] && [ -x "$B" ] || { echo "no test program: $B"; exit 1; }
(cd crates/dui && "$B" greeting --list | tail -4); echo "one run:"; (cd crates/dui && "$B" greeting --test-threads=2 2>&1 | command grep "^test result") || exit 1; n=0; bad=0
# Alone, then eight at a time, so that the machine is busier than with all page tests.
one(){ (cd crates/dui && "$B" greeting --test-threads=2) > "$OUT/r-$1.txt" 2>&1 && rm -f "$OUT/r-$1.txt"; }
for i in $(seq 25); do one "${c:0:7}-alone-$i"; done; echo "alone: $(ls "$OUT" | command grep -c "r-${c:0:7}-alone") of 25 failed"
for i in $(seq 25); do for k in 1 2 3 4 5 6 7 8; do one "${c:0:7}-busy-$i-$k" & done; wait; done; echo "busy: $(ls "$OUT" | command grep -c "r-${c:0:7}-busy") of 200 failed"
done; for f in $(ls "$OUT"/r-*.txt 2>/dev/null | head -40); do [ -e "$f" ] && { echo "== $f"; command grep -A12 "panicked" "$f" | cut -c1-900; }; done; exit 0
