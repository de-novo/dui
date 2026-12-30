set -eo pipefail
git apply <<'PATCH'
diff --git i/tools/check/examples/android-controls/tests.rs w/tools/check/examples/android-controls/tests.rs
index c4a6f9378..d16aa824b 100644
--- i/tools/check/examples/android-controls/tests.rs
+++ w/tools/check/examples/android-controls/tests.rs
@@ -483,3 +483,29 @@ fn retained_offset_pixels_distinguish_raw_and_visible_changes() -> Result<()> {
     assert!(a.effect(&a).is_err());
     Ok(())
 }
+
+#[test]
+fn export_style_inputs() -> Result<()> {
+    let mut calls = Vec::new();
+    let mut dirs = vec![];
+    for (res, density) in [(lengths()?,None),(sizing()?,Some(1)),(sizing()?,Some(2)),(placement::controls::resources(&placement::controls::cases()?)?,None)] {
+        let dir = tempfile::tempdir()?;
+        res.write(dir.path())?;
+        let first = calls.len();
+        calls.push(json!(["androidResources",[dir.path()]]));
+        for (_,xml) in res.layouts {
+            let mut options = json!({"direction":"ltr","resources":{"$reply":[first]}});
+            if let Some(z)=density { options["density"]=json!(z); }
+            let index = calls.len();
+            calls.push(json!(["androidLayout",["host",xml,options]]));
+            calls.push(json!([format!("{STYLE}#treeOf"),[{"$reply":[index]},{"scheme":"light","states":[]}]]));
+        }
+        dirs.push(dir);
+    }
+    let rows = batch(&calls)?;
+    let mut out = fs::File::create(root().join("target/style-pairs"))?;
+    for (i,c) in calls.iter().enumerate() {
+        if c[0]=="androidLayout" { writeln!(out,"{}\n{}",rows[i].get(),rows[i+1].get())?; }
+    }
+    Ok(())
+}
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
@@ -503,3 +503,50 @@ pub fn sized_as(frame: &Json) -> Vec<Json> {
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
+    let pairs = fs::read_to_string(repo.join("target/style-pairs"))?;
+    let mut lines = pairs.lines();
+    while let Some(input) = lines.next() {
+        let elements = super::json::parse(input)?;
+        let actual = styles.tree_of(elements.items(),"light",&Json::Arr(vec![]))?;
+        assert_eq!(actual.text(),lines.next().expect("old tree"));
+        count+=1;
+    }
+    eprintln!("all trees {count}");
+    Ok(())
+}
PATCH
rustup target add wasm32-unknown-unknown
npm run build:native-map
cargo test --locked -p dui-check --example android-controls export_style_inputs -- --nocapture 2>&1 | tee -a "$OUT/proof.log"
cargo test --locked -p dui-check --example gpui-pictures compare_style_trees -- --nocapture 2>&1 | tee -a "$OUT/proof.log"
