set +e +o pipefail
cat > $RUNNER_TEMP/trace.patch <<'PATCH'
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
PATCH
{ git apply $RUNNER_TEMP/trace.patch; git diff --stat
echo "== a save, traced"; cargo test --locked -p dui --test followed_page --no-run 2>&1 | grep -E -A9 "^error" | head -40
for i in 1 2 3 4 5; do echo "=== $i"; cargo test --locked -p dui --test followed_page -- a_save_while_the_map_fills --nocapture 2>&1 | grep -vE "^running|^$|Compiling|Finished" | cut -c1-260 | tail -150; done; } | tee $OUT/log.txt
exit 0
