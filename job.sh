cat > /tmp/prints.py <<'P'
def sub(f,a,b):
    s=open(f).read(); assert s.count(a)==1,(f,s.count(a),a); open(f,'w').write(s.replace(a,b))
f='crates/dui/src/main.rs'; s=open(f).read()
open(f,'w').write(s+'''
fn diag_now() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |it| it.as_millis())
}
/// Processor time of this thread in ms.
fn diag_cpu() -> f64 {
    let text = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap_or_default();
    text.split(' ').next().and_then(|it| it.parse::<f64>().ok()).unwrap_or(0.0) / 1e6
}
static ASKED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
fn diag_asked() -> u64 {
    ASKED.load(std::sync::atomic::Ordering::SeqCst)
}
''')
f='crates/dui/src/served_inputs.rs'
sub(f,'let Some(body) = answer(origin, &input) else','ASKED_HERE\n let Some(body) = answer(origin, &input) else')
sub(f,'ASKED_HERE','''crate::ASKED.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
if input.is_document() { eprintln!("DIAG {} asks {}", crate::diag_now(), input.url); }''')
f='crates/dui/src/viewer/live/rest.rs'
sub(f,'''            let started = Instant::now();
            let found_news = look_at_all(''','''            let started = Instant::now();
            let (diag_at, diag_before) = (crate::diag_now(), crate::diag_asked());
            let found_news = look_at_all(''')
sub(f,'''&mut changes, words);
            pause = pause_after(pause, found_news);
''','''&mut changes, words);
            eprintln!("DIAG {} look words={words} from={diag_at} requests={} found_news={found_news}", crate::diag_now(), crate::diag_asked() - diag_before);
            pause = pause_after(pause, found_news);
''')
f='crates/dui/src/browserless_expand/prepare/open_layout.rs'
sub(f,'        let since = Instant::now();\n','        let since = Instant::now();\n        let diag_cpu = crate::diag_cpu();\n')
sub(f,'        work.spent += since.elapsed();\n','''        work.spent += since.elapsed();
        eprintln!("DIAG {} open-layout number={} wall={:.0} cpu={:.0} load={} answered={}", crate::diag_now(), work.layouts, since.elapsed().as_secs_f64() * 1000.0, crate::diag_cpu() - diag_cpu, std::fs::read_to_string("/proc/loadavg").unwrap_or_default().split(' ').next().unwrap_or(""), answer.is_some());
''')
sub(f,'            self.work.refused = Some(limit);\n','            self.work.refused = Some(limit);\n            eprintln!("DIAG {} open-layout REFUSED {limit}", crate::diag_now());\n')
f='crates/dui/src/browserless_expand/prepare/follow.rs'
sub(f,'''                match step {
                    FollowStep::Settled(result, _)
''','''                eprintln!("DIAG {} step {} {}", crate::diag_now(), self.request.component, match &step {
                    FollowStep::Settled(..) => "settled".to_owned(),
                    FollowStep::Heard(words) => format!("heard {words:?}"),
                    FollowStep::Listens { .. } => "listens".to_owned(),
                    FollowStep::Quiet => "quiet".to_owned(),
                    FollowStep::Unchanged(_) => "unchanged".to_owned(),
                    FollowStep::Broken { reason, .. } => format!("broken {reason}"),
                    FollowStep::Computing { .. } => "computing".to_owned(),
                    FollowStep::Stuck { reason, .. } => format!("stuck {reason}"),
                });
                match step {
                    FollowStep::Settled(result, _)
''')
f='crates/dui/src/viewer/live/page.rs'
sub(f,'''    while !ended(cancel) {
        inner.change(cancel, |state| state.page = Openness::Opening);
''','''    while !ended(cancel) {
        eprintln!("DIAG {} opens {screen}", crate::diag_now());
        inner.change(cancel, |state| state.page = Openness::Opening);
''')
f='adapters/browserless-execute/run/server-words.mts'; s=open(f).read()
s=s.replace('''  if (typeof data !== "string") return;
''','''  {
    const text = typeof data === "string" ? data : `BINARY ${Buffer.from(data as ArrayBuffer).toString("latin1")}`;
    appendFileSync("/tmp/dui-words.log", `${Math.round(performance.timeOrigin + performance.now())} ${process.pid} ${process.argv[process.argv.indexOf("--base-url") + 1]} ${text.length} ${JSON.stringify(text.slice(0, 400))}\\n`);
  }
  if (typeof data !== "string") return;
''',1)
s=s.replace('import { errors','import { appendFileSync } from "node:fs";\nimport { errors',1); open(f,'w').write(s)
P
python3 /tmp/prints.py; git diff --stat; git rev-parse HEAD
cargo build --release --locked -p dui 2>&1 | grep -A12 '^error\|Finished' | head -60
cp target/release/dui "$OUT/dui"
