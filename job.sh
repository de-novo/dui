set -eo pipefail
file=crates/dui/tests/browserless_expand_cli/inert_declarations.rs
cat > "$OUT/test.rs" <<'TEST'

#[test]
fn ordinary_text_with_root_font_synthesis_none_has_a_known_size() {
    let (_, _, report) = execute_probe_element_fixture(
        "span",
        ":root{font-synthesis:none}.probe{display:inline-block}",
        "",
    );
    let reads = &report["measurementReads"]["reads"];
    assert_eq!(reads.as_array().expect("reads").len(), 1, "{reads}");
    assert_eq!(reads[0]["status"], "known", "{reads}");
}
TEST
failed=0
for rev in 1bf31d25bfa50f03fe9a9dd315d45059f697858a 78641a287560634c685f03466c3ec00fa9cfc902; do
  git switch --detach "$rev"
  cat "$OUT/test.rs" >> "$file"
  sed -i '/expect("reads").len(), 1,/i\    eprintln!("reads {reads}");' "$file"
  cargo test --locked -p dui --test browserless_expand_cli ordinary_text_with_root_font_synthesis_none_has_a_known_size -- --nocapture 2>&1 | tee "$OUT/$rev.log" || failed=1
  git restore "$file"
done
git apply <<'PATCH'
diff --git i/crates/dui-css/src/simple/grammars.rs w/crates/dui-css/src/simple/grammars.rs
index e640b7ff8..d323d0f72 100644
--- i/crates/dui-css/src/simple/grammars.rs
+++ w/crates/dui-css/src/simple/grammars.rs
@@ -11,6 +11,7 @@ pub(super) fn line_width(raw: &str) -> Option<V> {
     }
 }
 
+/// CSS Containment 2 §2: `strict` and `content` name fixed sets.
 pub(super) fn containment(raw: &str) -> Option<V> {
     let lower = raw.to_ascii_lowercase();
     words(match lower.as_str() {
diff --git i/crates/dui-expand/src/expander/inline_style.rs w/crates/dui-expand/src/expander/inline_style.rs
index 194a439da..74f8df307 100644
--- i/crates/dui-expand/src/expander/inline_style.rs
+++ w/crates/dui-expand/src/expander/inline_style.rs
@@ -30,7 +30,6 @@ struct KeyDeclarations {
 
 /// One string value of a style object, read as a CSS declaration.
 struct StringDeclaration<'v> {
-    css_key: &'v str,
     written: &'v str,
     value: &'v str,
     text: String,
@@ -231,7 +230,6 @@ impl InlineWriter<'_> {
             dui_css::syntax::split_declaration_importance(written);
         let runtime_decides = importance == Some(true);
         let string = StringDeclaration {
-            css_key,
             written,
             value: if runtime_decides {
                 without_importance
diff --git i/crates/dui-layout/src/engine/orthogonal/transpose.rs w/crates/dui-layout/src/engine/orthogonal/transpose.rs
index 2cdb77854..5109a6dd3 100644
--- i/crates/dui-layout/src/engine/orthogonal/transpose.rs
+++ w/crates/dui-layout/src/engine/orthogonal/transpose.rs
@@ -239,7 +239,7 @@ fn resolve_width(element: &mut sm::Element, across: Across) {
     }
 }
 
-/// The vertical root `element` as the root of its logical horizontal layout. `rtl` and
+/// The vertical root `element` as the root of its logical horizontal layout.
 pub(super) fn root(
     element: &sm::Element,
     flow: Flow,
PATCH
cargo clippy -p dui-expand --all-targets -- -D warnings 2>&1 | tee "$OUT/clippy.log"
exit "$failed"
