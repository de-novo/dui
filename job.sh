set +e +o pipefail
cat > $RUNNER_TEMP/trace.patch <<'PATCH'
diff --git i/crates/dui/src/viewer/live.rs w/crates/dui/src/viewer/live.rs
index f79e4c42a..e42d1502f 100644
--- i/crates/dui/src/viewer/live.rs
+++ w/crates/dui/src/viewer/live.rs
@@ -640,7 +640,10 @@ impl Inner {
 
     /// The caller holds the viewer lock and has checked cancellation and any worker receipt.
     fn commit(&self, state: &mut LiveState, change: impl FnOnce(&mut LiveState)) {
+        let cards = |state: &LiveState| state.screens.report(None).iter().map(|c| format!("{}={}#{} {}", c["screen"], c["condition"], c["picture"]["number"], c["reason"])).collect::<Vec<_>>();
+        let before = cards(state);
         state.update(self.common.next_revision(), change);
+        for card in cards(state) { if !before.contains(&card) { eprintln!("C {} {}", turns::ms(Instant::now()), card); } }
         if state.screens.take_need() {
             self.source.session.need_sources();
         }
diff --git i/crates/dui/src/viewer/live/rest.rs w/crates/dui/src/viewer/live/rest.rs
index b4314cc52..edfd84b89 100644
--- i/crates/dui/src/viewer/live/rest.rs
+++ w/crates/dui/src/viewer/live/rest.rs
@@ -310,6 +310,7 @@ fn take_load(
     let revision = state.revision;
     let newer = differs(&state.answers, &outcome.inputs);
     let unchecked = is_unchecked(state, last_news, &outcome.inputs);
+    eprintln!("L {} {screen} ok {} newer {newer} unchecked {unchecked} first {first:?}", super::turns::ms(Instant::now()), outcome.picture.is_ok());
     let recheck = outcome.picture.is_ok() && (unchecked || first.is_some() && newer);
     let lost = state.screens.finish(screen, outcome, revision);
     if recheck && lost.is_none() {
diff --git i/crates/dui/src/viewer/live/turns.rs w/crates/dui/src/viewer/live/turns.rs
index ab3df3e02..1f7d1766f 100644
--- i/crates/dui/src/viewer/live/turns.rs
+++ w/crates/dui/src/viewer/live/turns.rs
@@ -23,6 +23,12 @@ fn confirmed_waits(rounds: u32) -> u32 {
     2_u32.saturating_pow(rounds.saturating_sub(2).min(16))
 }
 
+static ZERO: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);
+pub(super) fn ms(at: Instant) -> i64 {
+    let zero = *ZERO;
+    if at >= zero { i64::try_from((at - zero).as_millis()).unwrap_or(0) } else { -i64::try_from((zero - at).as_millis()).unwrap_or(0) }
+}
+
 #[derive(Default)]
 pub(super) struct Turns {
     /// Counts what asks for a look at all screens: words of the server and ends of loading.
@@ -81,6 +87,7 @@ impl Turns {
         is_repeated: bool,
         dui_asks: bool,
     ) {
+        eprintln!("T {} hear {:?} echoed {:?} outside {:?} words {} looked {} rounds {} conf {}", crate::viewer::live::turns::ms(Instant::now()), (can_be_echo, is_repeated, dui_asks), self.echoed.map(|e| e.map(|i| crate::viewer::live::turns::ms(i))), self.outside.map(crate::viewer::live::turns::ms), self.words, self.looked, self.rounds, self.is_confirming);
         // What follows nothing is the first word.
         let is_first = self.taking_in.is_none() || self.is_nothing;
         self.is_nothing = false;
@@ -135,6 +142,7 @@ impl Turns {
     /// it whenever it comes, so it always asks for a look, for a page with a clock more and more
     /// rarely.
     pub(super) fn drew_by_itself(&mut self, now: Instant) -> bool {
+        eprintln!("T {} drew {:?} echoed {:?} outside {:?} words {} looked {} rounds {} conf {}", crate::viewer::live::turns::ms(Instant::now()), "", self.echoed.map(|e| e.map(|i| crate::viewer::live::turns::ms(i))), self.outside.map(crate::viewer::live::turns::ms), self.words, self.looked, self.rounds, self.is_confirming);
         let is_unasked = self.taking_in.is_none() && self.sees_saves;
         if is_unasked {
             self.answer(now, true);
@@ -150,6 +158,7 @@ impl Turns {
     /// A file was `saved`, and the server `is_heard` to have said something new after that. Otherwise
     /// what was taken for an answer to dui can have been about it. This gives when that came.
     pub(super) fn save(&mut self, saved: Saved, is_heard: bool) -> Option<Instant> {
+        eprintln!("T {} save {:?} echoed {:?} outside {:?} words {} looked {} rounds {} conf {}", crate::viewer::live::turns::ms(Instant::now()), (is_heard, crate::viewer::live::turns::ms(saved.after)), self.echoed.map(|e| e.map(|i| crate::viewer::live::turns::ms(i))), self.outside.map(crate::viewer::live::turns::ms), self.words, self.looked, self.rounds, self.is_confirming);
         self.saved = Some(saved.before);
         if is_heard {
             return None;
@@ -210,12 +219,14 @@ impl Turns {
 
     /// All screens have to be looked at again: something came from outside.
     pub(super) fn ask(&mut self) {
+        eprintln!("T {} ask {:?} echoed {:?} outside {:?} words {} looked {} rounds {} conf {}", crate::viewer::live::turns::ms(Instant::now()), "", self.echoed.map(|e| e.map(|i| crate::viewer::live::turns::ms(i))), self.outside.map(crate::viewer::live::turns::ms), self.words, self.looked, self.rounds, self.is_confirming);
         self.news += 1;
         self.look_again();
     }
 
     /// The same because of what dui did itself.
     pub(super) fn look_again(&mut self) {
+        eprintln!("T {} look_again {:?} echoed {:?} outside {:?} words {} looked {} rounds {} conf {}", crate::viewer::live::turns::ms(Instant::now()), "", self.echoed.map(|e| e.map(|i| crate::viewer::live::turns::ms(i))), self.outside.map(crate::viewer::live::turns::ms), self.words, self.looked, self.rounds, self.is_confirming);
         self.words += 1;
     }
 
@@ -265,17 +276,20 @@ impl Turns {
 
     /// All screens are looked at from now on.
     pub(super) fn begin_look(&mut self) {
+        eprintln!("T {} begin_look {:?} echoed {:?} outside {:?} words {} looked {} rounds {} conf {}", crate::viewer::live::turns::ms(Instant::now()), "", self.echoed.map(|e| e.map(|i| crate::viewer::live::turns::ms(i))), self.outside.map(crate::viewer::live::turns::ms), self.words, self.looked, self.rounds, self.is_confirming);
         let are_answers = |[first, _]: [Instant; 2]| self.are_answers(first);
         self.is_confirming = self.asked().is_none() && self.echoed.is_some_and(are_answers);
     }
 
     /// Another screen loads, which can make the server speak as well.
     pub(super) fn begin_load(&mut self) {
+        eprintln!("T {} begin_load {:?} echoed {:?} outside {:?} words {} looked {} rounds {} conf {}", crate::viewer::live::turns::ms(Instant::now()), "", self.echoed.map(|e| e.map(|i| crate::viewer::live::turns::ms(i))), self.outside.map(crate::viewer::live::turns::ms), self.words, self.looked, self.rounds, self.is_confirming);
         self.is_confirming = false;
     }
 
     /// All screens were looked at for so many `words`, from `started` on.
     pub(super) fn look(&mut self, words: u64, started: Instant) {
+        eprintln!("T {} look {:?} echoed {:?} outside {:?} words {} looked {} rounds {} conf {}", crate::viewer::live::turns::ms(Instant::now()), (words, crate::viewer::live::turns::ms(started)), self.echoed.map(|e| e.map(|i| crate::viewer::live::turns::ms(i))), self.outside.map(crate::viewer::live::turns::ms), self.words, self.looked, self.rounds, self.is_confirming);
         self.looked = words;
         let later = self.echoed.filter(|[_, last]| *last >= started);
         self.echoed = later.map(|[_, last]| [last; 2]);
diff --git i/crates/dui/tests/followed_page/developer_server.rs w/crates/dui/tests/followed_page/developer_server.rs
index a671a67e3..43b0b2aeb 100644
--- i/crates/dui/tests/followed_page/developer_server.rs
+++ w/crates/dui/tests/followed_page/developer_server.rs
@@ -792,7 +792,11 @@ fn dui_from(root: &Path, executable: &Path) -> Command {
         .env("TMPDIR", temporary)
         // The page of a server has the zone of the computer.
         .env("TZ", "UTC")
-        .stderr(Stdio::null());
+        .stderr({
+            let thread = std::thread::current();
+            let name = thread.name().unwrap_or("none").replace("::", "-");
+            fs::OpenOptions::new().create(true).append(true).open(format!("/tmp/tr-{name}.log")).expect("trace")
+        });
     command
 }
 
PATCH
cat > $RUNNER_TEMP/fix.patch <<'PATCH'
diff --git i/crates/dui/src/viewer/live/turns.rs w/crates/dui/src/viewer/live/turns.rs
index ab3df3e02..10de83384 100644
--- i/crates/dui/src/viewer/live/turns.rs
+++ w/crates/dui/src/viewer/live/turns.rs
@@ -278,7 +278,9 @@ impl Turns {
     pub(super) fn look(&mut self, words: u64, started: Instant) {
         self.looked = words;
         let later = self.echoed.filter(|[_, last]| *last >= started);
-        self.echoed = later.map(|[_, last]| [last; 2]);
+        // What came from outside waits no longer because an answer came after it.
+        let outside = self.outside.filter(|outside| *outside >= started);
+        self.echoed = later.map(|[_, last]| [outside.map_or(last, |it| it.min(last)), last]);
     }
 
     /// Whether a screen may load that nobody waits for: what the server says now can make another
@@ -475,6 +477,26 @@ mod tests {
         assert_eq!(turns.asked(), None);
     }
 
+    #[test]
+    fn a_save_during_a_look_does_not_wait_like_the_answers_after_it() {
+        let start = Instant::now();
+        let after = |seconds| start + Duration::from_secs(seconds);
+        let mut turns = Turns::default();
+        turns.see_saves();
+        turns.ask();
+        let words = turns.asked().expect("a look");
+        turns.begin_look();
+        let saved = Saved {
+            after: after(1),
+            before: after(1),
+        };
+        assert_eq!(turns.save(saved, false), None);
+        turns.hear(after(2), true, true, true);
+        turns.end_echo(after(2));
+        turns.look(words, start);
+        assert!(turns.due(after(1) + ECHO_WAIT, true).is_some());
+    }
+
     #[test]
     fn a_server_with_a_new_word_for_each_question_is_asked_more_and_more_rarely() {
         let start = Instant::now();
PATCH
S="the_server_refuses overlapping_save_rechecks never_opens_makes the_map_fills a_map_that_fills"
t() { cargo test --locked -p dui --test followed_page --no-run 2>&1 | grep -E -A12 "^error" | head -60; for i in $(seq $2); do rm -f /tmp/tr-*.log; cargo test --locked -p dui --test followed_page -- $S --nocapture 2>&1 | grep -E "^test .*FAILED|panicked|test result|no longer|^all others|^dui sees|^the others|^it is there"; mkdir -p $OUT/$1-$i; cp /tmp/tr-*map_fills*.log $OUT/$1-$i/; done; }
{ git apply $RUNNER_TEMP/trace.patch
echo "== traced"; t traced 3
sed -i 's/^        self.echoed = later.map(|\[_, last\]| \[last; 2\]);/        let outside = self.outside.filter(|outside| *outside >= started);\n        self.echoed = later.map(|[_, last]| [outside.map_or(last, |it| it.min(last)), last]);/' crates/dui/src/viewer/live/turns.rs; git diff -- crates/dui/src/viewer/live/turns.rs | grep -c "outside.map_or"; echo "== with the suspected fix"; t fixed 4; } | tee $OUT/log.txt
exit 0
