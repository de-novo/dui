# One new test under load, with a note of each opening of the page and its reason. The notes are only in this run.
set +e; set -uo pipefail
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0; npm ci --no-audit --no-fund > $OUT/npm.log 2>&1
cat > $OUT/trace.patch <<'PATCH'
diff --git i/crates/dui/src/browserless_expand.rs w/crates/dui/src/browserless_expand.rs
index 64d0a74c1..75365634e 100644
--- i/crates/dui/src/browserless_expand.rs
+++ w/crates/dui/src/browserless_expand.rs
@@ -111,3 +111,11 @@ pub(crate) use routes::{normalize_route_path, served_address};
 pub(crate) use runtime_stylesheets::KnownStylesheets;
 pub(crate) use selected_state::{layered_values, selected_state_name};
 pub use verification::{executed_verification, label_fallback, label_success};
+
+pub(crate) fn trace(text: String) {
+    use std::io::Write as _;
+    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open("/tmp/dui-font-trace") {
+        let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|t| t.as_millis() % 1_000_000).unwrap_or_default();
+        let _ = writeln!(file, "{at} {text}");
+    }
+}
diff --git i/crates/dui/src/browserless_expand/prepare/layout_bridge.rs w/crates/dui/src/browserless_expand/prepare/layout_bridge.rs
index 95ef0bffa..19890f42c 100644
--- i/crates/dui/src/browserless_expand/prepare/layout_bridge.rs
+++ w/crates/dui/src/browserless_expand/prepare/layout_bridge.rs
@@ -342,6 +342,7 @@ impl<'a> LayoutBridge<'a> {
                         .replay(&routes, feedback_path.to_owned(), &reply_paths)
                         .map_err(BridgeStop::Probe)?;
                     self.times.add(Step::Run, since);
+                    crate::browserless_expand::trace(format!("  ROUND {round} replayed with {}", self.known.given.as_ref().map(|g| g.to_string()).unwrap_or_default().chars().take(400).collect::<String>()));
                     let before = run.replace(output, model);
                     let fonts = std::mem::take(&mut self.loaded_fonts);
                     self.known.given = Some(feedback);
diff --git i/crates/dui/src/viewer/live/page.rs w/crates/dui/src/viewer/live/page.rs
index 8cbb67256..134ed5b95 100644
--- i/crates/dui/src/viewer/live/page.rs
+++ w/crates/dui/src/viewer/live/page.rs
@@ -97,6 +97,7 @@ pub(super) fn follow(inner: &Inner, screen: &str, cancel: &Arc<AtomicBool>) {
             overtaken: overtaken.as_ref(),
             keeps_fonts: std::mem::take(&mut was_refused),
         };
+        crate::browserless_expand::trace(format!("OPEN {screen} keeps_fonts {} kept {is_kept_right}", opening.keeps_fonts));
         let run = |attempt: &Arc<AtomicBool>, at_rest: &AtomicBool| {
             open(inner, screen, opening, attempt, at_rest)
         };
@@ -108,6 +109,7 @@ pub(super) fn follow(inner: &Inner, screen: &str, cancel: &Arc<AtomicBool>) {
         let Some((mut found, end)) = end else {
             continue;
         };
+        crate::browserless_expand::trace(format!("END {screen} was_open {} refused {:?} missed {} lost {} overtaken {} end {:?}", found.was_open, found.refused, found.missed.is_some(), found.lost.is_some(), found.overtaken.is_some(), end));
         let is_overtaken = found.overtaken.is_some();
         if is_overtaken || found.is_whole {
             overtaken = found.overtaken.take();
diff --git i/crates/dui/tests/followed_page/fonts_built_later.rs w/crates/dui/tests/followed_page/fonts_built_later.rs
index b23972ab6..808557c98 100644
--- i/crates/dui/tests/followed_page/fonts_built_later.rs
+++ w/crates/dui/tests/followed_page/fonts_built_later.rs
@@ -193,6 +193,7 @@ fn a_font_that_goes_on_changing_opens_no_page_for_ever() {
     server.set_gate(None);
     for content in [REGULAR, wide.as_slice()].iter().cycle().take(200) {
         viewer.save_bytes(FONT_FILE, content);
+        if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open("/tmp/dui-font-trace") { use std::io::Write as _; let _ = writeln!(f, "W gate {} {:?}", server.worker_requests(GATE) - before, viewer.card().condition); }
         thread::sleep(Duration::from_millis(50));
     }
     // A while after the last save, dui looks once whether the server has anything new for it.
PATCH
git apply -p1 $OUT/trace.patch || exit 6
cargo test --locked -p dui --test followed_page --no-run > $OUT/build.log 2>&1 || { tail -30 $OUT/build.log; exit 5; }
L=; for i in $(seq 8); do (while :; do :; done) & L="$L $!"; done
for i in $(seq 8); do : > /tmp/dui-font-trace; echo "=== $i"; timeout 400 cargo test --locked -p dui --test followed_page -- goes_on_changing 2>&1 | grep -E "^test .*(ok|FAILED)$|left:|right:|: Card"; uniq -f1 /tmp/dui-font-trace > $OUT/trace.$i; grep -v ^W $OUT/trace.$i | cut -c1-330; done
kill $L; exit 0
