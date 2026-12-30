set +e +o pipefail
f() { grep -E -A9 "^error|FAILED|panicked|test result|^warning|asked for|no longer current" | cut -c1-700 | head -${1:-60}; }
L=crates/dui/src/viewer/live
{ echo "== as it is"; cargo test --locked -p dui --bin dui -- viewer::live 2>&1 | grep -E -A9 "^error|panicked|test result|^warning" | head -60
cargo test --locked -p dui --test followed_page -- while_the_map_fills a_map_that_fills --nocapture 2>&1 | f 60
echo "== with a trace"; python3 - <<'P'
p='crates/dui/src/viewer/live/rest.rs'; s=open(p).read()
s=s.replace("    let recheck = outcome.picture","    eprintln!(\"TRACE load {screen} newer={newer} unchecked={unchecked} first={first:?} hears={} news_changed={}\", state.hears_something_unclear(), state.last_news != last_news);\n    let recheck = outcome.picture",1)
s=s.replace("            let started = Instant::now();\n            let _asking","            eprintln!(\"TRACE look {words}\");\n            let started = Instant::now();\n            let _asking",1)
open(p,'w').write(s)
p='crates/dui/src/viewer/live/turns.rs'; s=open(p).read()
s=s.replace("        self.words += 1;","        self.words += 1; eprintln!(\"TRACE ask {} {}\", self.words, std::backtrace::Backtrace::force_capture().to_string().lines().filter(|l| l.contains(\"viewer::live\") && !l.contains(\"look_again\")).take(3).collect::<Vec<_>>().join(\" < \"));",1)
s=s.replace("        self.taking_in = Some(now);\n        self.is_unclear = can_be_echo;","        self.taking_in = Some(now);\n        eprintln!(\"TRACE hear own={is_own} repeated={is_repeated} asks={dui_asks} echo={can_be_echo}\");\n        self.is_unclear = can_be_echo;",1)
open(p,'w').write(s)
P
sed -i '795s/Stdio::null()/Stdio::inherit()/' crates/dui/tests/followed_page/developer_server.rs; git diff --stat | tail -1; cargo test --locked -p dui --test followed_page -- a_map_that_fills --nocapture 2>&1 | grep -E "TRACE|asked for|^error|test result" | cut -c1-400 | head -250; } | tee $OUT/log.txt
exit 0
