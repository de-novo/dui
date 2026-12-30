set -u
python3 - <<'P'
p='crates/dui/tests/followed_page/echoes.rs'
s=open(p).read()
old='''    assert!((0..4).any(|_| rests()), "dui asks for more after each try");
    assert!(rests(), "it stays like that");
}'''
assert s.count(old)==1
new='''    let _ = &rests;
    let start = Instant::now();
    let (mut quiet, mut late) = (false, false);
    for window in 0..12 {
        let before = server.asked.lock().expect("asked").clone();
        let tries = server.questions("/feed");
        wait_until("it tries again", || server.questions("/feed") >= tries + 8);
        let now = server.asked.lock().expect("asked").clone();
        let new: Vec<_> = now.iter().filter(|(path, n)| *path != "/feed" && before.get(*path) != Some(*n))
            .map(|(path, n)| format!("{path} +{}", n - before.get(path).copied().unwrap_or(0))).collect();
        let cards: Vec<_> = viewer.cards().iter().map(|(name, card)| format!("{name}={}", card.condition)).collect();
        println!("WINDOW {window} at {:.1} s: {new:?} {cards:?}", start.elapsed().as_secs_f32());
        late |= quiet && !new.is_empty();
        quiet |= new.is_empty();
    }
    assert!(!late, "LATE QUESTION");
}'''
open(p,'w').write(s.replace(old,new))
P
cargo test --locked -p dui --test followed_page --no-run || exit 1
T=a_connection_that_never_opens_makes_dui_ask_for_nothing
for n in 1 2 3; do
  echo "== whole set $n"; cargo test --locked -p dui --test followed_page -- --show-output 2>&1 | grep -E "WINDOW|$T|LATE|test result|FAILED"
  echo "== alone $n"; cargo test --locked -p dui --test followed_page -- "$T" --show-output 2>&1 | grep -E "WINDOW|LATE|test result"
done | tee "$OUT/who.txt"
exit 0
