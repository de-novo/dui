# One font test of an open page, 20 times under load, with a line for each step of the test. Counts, no times.
set +e; set -uo pipefail
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0; npm ci --no-audit --no-fund > $OUT/npm.log 2>&1; bad=0
python3 - <<'P'
p='crates/dui/tests/followed_page/fonts_built_later.rs'; s=open(p).read()
a='        viewer.save_bytes(".next/dev/static/shop.ttf", content);\n        server.wait_for_the_open_page();\n        server.tell("built");\n'
assert s.count(a)==1
s=s.replace(a,'''        let name = if content == REGULAR { "REGULAR" } else { "WIDE" };
        eprintln!("STEP {name} save, last picture {:?} openings {} there {:?}", last.0, server.openings(), server.pages());
        viewer.save_bytes(".next/dev/static/shop.ttf", content);
        server.wait_for_the_open_page();
        server.tell("built");
        eprintln!("STEP {name} told, card {:?} openings {} there {:?}", viewer.card(), server.openings(), server.pages());
''')
open(p,'w').write(s)
P
[ $? = 0 ] || exit 6
cargo test --locked -p dui --test followed_page --no-run > $OUT/build.log 2>&1 || { tail -30 $OUT/build.log; exit 5; }
L=; for i in $(seq 6); do (while :; do :; done) & L="$L $!"; done
for i in $(seq 20); do timeout 300 cargo test --locked -p dui --test followed_page -- --nocapture --exact fonts_built_later::a_font_that_is_built_after_the_map_is_measured_and_given_to_the_viewers > $OUT/old.$i.log 2>&1; r=$?; echo "old $i: exit $r"; [ $r = 0 ] || { bad=$((bad+1)); grep -E "^STEP|: Card|panicked" $OUT/old.$i.log | cut -c1-300; }; done
kill $L; echo "failed: $bad of 20"; [ $bad = 0 ]
