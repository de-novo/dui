set -eo pipefail
git apply <<'PATCH'
diff --git i/tools/check/examples/gpui-pictures/platform/native.rs w/tools/check/examples/gpui-pictures/platform/native.rs
index 531f68eb5..2e77b01a6 100644
--- i/tools/check/examples/gpui-pictures/platform/native.rs
+++ w/tools/check/examples/gpui-pictures/platform/native.rs
@@ -69,7 +69,7 @@ impl<'a> Native<'a> {
         let Some(host) = host.as_mut() else {
             return Err("the converters did not start".into());
         };
-        writeln!(host.input, "{}", Json::Arr(calls).text())?;
+        writeln!(host.input, "{}", Json::Arr(calls.clone()).text())?;
         host.input.flush()?;
         let mut line = String::new();
         if host.output.read_line(&mut line)? == 0 {
@@ -85,6 +85,7 @@ impl<'a> Native<'a> {
         if replies.len() != count {
             return Err("the converters gave another number of replies".into());
         }
+        if calls.first().is_some_and(|c| c.text().contains("style-cases.mjs")) { assert_eq!(Json::Arr(replies.clone()).text(), line.trim_end()); }
         let told = |reply: Json| {
             if reply["$undefined"].truthy() {
                 Json::Absent
diff --git i/tools/check/examples/gpui-pictures/platform/styles.rs w/tools/check/examples/gpui-pictures/platform/styles.rs
index c032dfa34..24989b14f 100644
--- i/tools/check/examples/gpui-pictures/platform/styles.rs
+++ w/tools/check/examples/gpui-pictures/platform/styles.rs
@@ -503,3 +503,42 @@ pub fn sized_as(frame: &Json) -> Vec<Json> {
         .map(|side| declare(side, px(&frame[side])))
         .to_vec()
 }
+
+#[test]
+fn compare_style_trees() -> Result<()> {
+    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize()?;
+    let native = Native::new(&repo);
+    let styles = Styles { repo: &repo, native: &native };
+    let mut count = 0;
+    for platform in ["Compose", "Flutter", "GTK", "Android"] {
+        let file = if platform == "Android" { "android-layouts".into() } else { format!("{}-styles", platform.to_lowercase()) };
+        let data = super::json::read(&repo.join(format!("rules/controls/measured/{file}.v1.json")))?;
+        for (name, case) in data["cases"].entries() {
+            let mut compare = |calls: Vec<Json>, tree: Json| -> Result<()> {
+                let old = native.batch(calls)?.pop().ok_or("missing tree")?.text();
+                let new = tree.text();
+                if old != new {
+                    let at = old.bytes().zip(new.bytes()).take_while(|(a,b)|a==b).count();
+                    return Err(format!("{name} at {at}: {:?} vs {:?}",old.get(at.saturating_sub(16)..at+48),new.get(at.saturating_sub(16)..at+48)).into());
+                }
+                count += 1;
+                Ok(())
+            };
+            if platform == "Android" {
+                for scheme in ["light","dark"] {
+                    for scale in [1.,2.] {
+                        let density = android_picture_density(&data["system"],scale);
+                        compare(vec![call("adapters/render-gpui/scripts/style-cases.mjs#androidTree", [case.clone(),scheme.into(),data["system"].clone(),scale.into()])],styles.android_tree(case,scheme,density)?)?;
+                    }
+                }
+            } else {
+                let calls = vec![call("adapters/render-gpui/scripts/style-cases.mjs#factTree",[platform]),call("invoke",[reply(0),case.clone()])];
+                let tree = if case["tree"]["type"].truthy() { styles.widget_tree(platform,&case["tree"])? } else { styles.fact_tree(platform,case,"light")? };
+                compare(calls,tree)?;
+            }
+        }
+        eprintln!("{platform} cumulative {count}");
+    }
+    eprintln!("all trees {count}");
+    Ok(())
+}
PATCH
rustup target add wasm32-unknown-unknown
npm run build:native-map
cargo test --locked -p dui-check --example gpui-pictures compare_style_trees -- --nocapture 2>&1 | tee -a "$OUT/proof.log"
