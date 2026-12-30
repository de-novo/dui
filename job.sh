set +e +o pipefail
f() { grep -E -A9 "^error|FAILED|panicked|test result|^warning|^AT|the others show" | cut -c1-900 | head -${1:-60}; }
L=crates/dui/src/viewer/live; T=crates/dui/tests/followed_page/echoes.rs
{ echo "== as it is"; cargo test --locked -p dui --bin dui -- viewer::live silent_save 2>&1 | f 150
echo "== the page tests as they are"; cargo test --locked -p dui --test followed_page -- --nocapture echoes 2>&1 | f 80
sed -i 's|^    let rests = .*|    let begun = std::time::Instant::now(); let rests = \|\| { eprintln!("AT {:?}: {} asked, pictures {:?}", begun.elapsed(), all_questions(\&server), viewer.cards().values().map(\|c\| (c.condition.clone(), c.picture)).collect::<Vec<_>>());|' $T; sed -i 's/    server.tell("saved");/    server.tell("saved"); std::thread::sleep(Duration::from_secs(20)); eprintln!("AT the end {}", all_questions(\&server)); std::thread::sleep(Duration::from_secs(10)); eprintln!("AT the end {}", all_questions(\&server));/' $T; git diff --stat | tail -1
echo "== how much is asked"; cargo test --locked -p dui --test followed_page -- --nocapture dui_asks_for_nothing 2>&1 | f 80
echo "== an answer asks for no look"; sed -i 's/if !self.is_confirming {/if false {/' $L/turns.rs; git diff --stat | tail -1; cargo test --locked -p dui --bin dui -- viewer::live::rest viewer::live::turns 2>&1 | f 60; git checkout -q $L
echo "== every answer asks for a look"; sed -i 's/if !self.is_confirming {/if true {/' $L/turns.rs; git diff --stat | tail -1; cargo test --locked -p dui --bin dui -- viewer::live::rest viewer::live::turns 2>&1 | f 60; git checkout -q $L
echo "== the code before"; git checkout -q 0282986d8723d1c2a1e6e7f13ca4cdabf53cd87e -- crates/dui/src; rm -f $L/asking.rs; cargo test --locked -p dui --test followed_page -- --nocapture dui_asks_for_nothing 2>&1 | f 80; } | tee $OUT/log.txt
exit 0
