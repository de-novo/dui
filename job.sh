# The width proof of each query container on the two dashboards of next-shadcn-admin, without and with a fix.
R=$PWD; W=$HOME/w; mkdir -p $W $OUT/logs; export npm_config_fund=false npm_config_audit=false NEXT_TELEMETRY_DISABLED=1 BROWSER=none HUSKY=0
(set -e; git init -q $W/app; cd $W/app; git fetch -q --depth=1 https://github.com/arhamkhnz/next-shadcn-admin-dashboard.git 9a84df667f3b8f9e9bc5d150555f2fc83d8a5637; git checkout -q -f FETCH_HEAD; npm ci --ignore-scripts
sed -i "s/min-w-0 flex-1 overflow-x-hidden p-4/min-w-0 flex-1 overflow-x-hidden [scrollbar-width:none] p-4/" "src/app/(main)/dashboard/layout.tsx"; git diff --stat; npm run build) > $OUT/logs/install.log 2>&1 & I=$!
cat > $W/dbg.patch <<'PATCH_END'
diff --git i/crates/dui-layout-reads/src/query_containers.rs w/crates/dui-layout-reads/src/query_containers.rs
index 008428068..fe5e634a7 100644
--- i/crates/dui-layout-reads/src/query_containers.rs
+++ w/crates/dui-layout-reads/src/query_containers.rs
@@ -526,7 +526,29 @@ impl<'a> Context<'a> {
             .collect()
     }
 
+    #[allow(clippy::all)]
+    fn tmp_proof(&mut self, id: &str) {
+        use std::io::Write;
+        let Ok(file) = std::env::var("DUI_TMP_PROOF") else { return };
+        if self.elements.get(id).is_none_or(|e| proven_inline_size_container_type(e.element).is_none()) { return; }
+        let mut line = format!("{id} input={}", self.container_width_input_proven(id));
+        if let Some(f) = self.fact(id) { line += &format!(" contained={} sbi={:?}", f.inline_size_contained, f.scrollbar_inline_unknowns); }
+        if let Some(node) = self.boxes.get(id).copied() {
+            line += &format!(" own={} width={} unresolved={:?}", self.container_width_own_proven(id, node), node.width, node.unresolved);
+        }
+        let all = self.unknowns.iter().map(|(u, (_, t))| (u.clone(), *t)).collect::<Vec<_>>();
+        for (u, t) in all {
+            if u == id || self.ancestor_or_self(id, &u) || self.inline_size_containment_shield(&u, id) { continue; }
+            if self.container_width_input_proven(&u) && self.boxes.get(&u).copied().is_some_and(|n| self.container_width_own_proven(&u, n)) { continue; }
+            if self.unknown_affects_read_axis(&u, id, t, DependencyAxis::InlineSize) && (t != Taint::LayoutScope || !self.column_isolates_inline_read(id, &u)) {
+                line += &format!("\n    blocks {u} scope={}", t == Taint::LayoutScope);
+            }
+        }
+        if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(file) { let _ = writeln!(f, "{line}"); }
+    }
+
     pub(super) fn proven_container_inline_width(&mut self, id: &str) -> Option<f64> {
+        self.tmp_proof(id);
         if !self.container_width_input_proven(id) {
             return None;
         }
PATCH_END
cat > $W/fix.patch <<'PATCH_END'
diff --git a/crates/dui-layout/src/engine/container_units/stretched_items.rs b/crates/dui-layout/src/engine/container_units/stretched_items.rs
index 80e5fcc13..c075ad211 100644
--- a/crates/dui-layout/src/engine/container_units/stretched_items.rs
+++ b/crates/dui-layout/src/engine/container_units/stretched_items.rs
@@ -1,7 +1,10 @@
 //! The items that a flex container makes as wide as the room it has for them, whatever is in them.
 
 use super::sizing_proof::atomic_parent_context_unproven;
-use crate::engine::tree_build::record::{Record, record_geometry_unproven};
+use crate::engine::{
+    containment::INLINE_SIZE_UNSUPPORTED,
+    tree_build::record::{Record, record_geometry_unproven},
+};
 use dui_core::source_model as sm;
 use taffy::prelude::{FlexDirection, FlexWrap, Style};
 
@@ -33,8 +36,13 @@ pub(super) fn column_item_stretches_inline(
         // With no ratio or inline gutter feedback, the item's block limits
         // cannot change the single line's definite cross size (Flexbox §9.4).
         // The caller has already rejected inline scrollbar risk.
+        // Containment that is not laid out leaves the contents in the width that the item asks
+        // for. A stretched item does not get that width.
         && !record.unresolved.iter().any(|entry| {
             use sm::StyleProperty as P;
+            if INLINE_SIZE_UNSUPPORTED.contains(&entry.as_str()) {
+                return false;
+            }
             match crate::unresolved_entry_property(entry) {
                 Some(P::Height | P::MinHeight | P::MaxHeight) if style.aspect_ratio.is_none() => false,
                 property => property.is_none_or(crate::property_affects_geometry),
diff --git a/crates/dui-layout/src/engine/tests/container_unit_layout.rs b/crates/dui-layout/src/engine/tests/container_unit_layout.rs
index 7b0b74ca7..13a6c872b 100644
--- a/crates/dui-layout/src/engine/tests/container_unit_layout.rs
+++ b/crates/dui-layout/src/engine/tests/container_unit_layout.rs
@@ -500,6 +500,57 @@ fn column_stretch_requires_a_definite_single_line_cross_size() {
     }
 }
 
+/// The settings page of shadcn-store: a query container in a column, with a label for screen
+/// readers in it. The label is out of the flow, as wide as its text and counts from outside the
+/// container, so the contents are not laid out apart from it. A stretched item is as wide as
+/// the column all the same: 358 px at 390x844 and 896 px at 1440x920 in Chrome 159.
+#[test]
+fn a_label_that_leaves_a_container_does_not_hide_the_stretched_width() {
+    use sm::StyleProperty as P;
+    let case = |width: f64, item_rules: Vec<_>| {
+        let mut label = element("label", "label", vec![text("t", "Bio")]);
+        label.style.extend([
+            declaration(P::Position, keyword("absolute")),
+            declaration(P::Height, px(1.)),
+        ]);
+        let mut item = element("item", "div", vec![sm::Node::Element(label)]);
+        item.style.extend([
+            declaration(P::Display, keyword("flex")),
+            declaration(P::Direction, keyword("column")),
+            declaration(P::ContainerType, keyword("inline-size")),
+        ]);
+        item.style.extend(item_rules);
+        let mut column = element("column", "div", vec![sm::Node::Element(item)]);
+        column.style.extend([
+            declaration(P::Display, keyword("flex")),
+            declaration(P::Direction, keyword("column")),
+            declaration(P::Width, px(width)),
+        ]);
+        let root = element("root", "div", vec![sm::Node::Element(column)]);
+        let (tree, facts) = layout_test_tree_facts(root);
+        let item = box_by_id(&tree, "item");
+        assert!(
+            item.unresolved
+                .iter()
+                .any(|entry| entry == crate::engine::containment::INLINE_SIZE_UNSUPPORTED[1]),
+            "{:?}",
+            item.unresolved
+        );
+        (facts["item"].inline_size_input_proven, item.width)
+    };
+    for width in [358., 896.] {
+        assert_eq!(case(width, vec![]), (true, width));
+    }
+    for (property, value) in [
+        (P::AlignSelf, "start"),
+        (P::MarginStart, "auto"),
+        (P::MarginEnd, "auto"),
+    ] {
+        let rules = vec![declaration(property, keyword(value))];
+        assert!(!case(358., rules).0, "{property:?}");
+    }
+}
+
 /// Flexbox §4.5: only along the line does the automatic minimum of an item count its contents.
 #[test]
 fn a_width_across_the_line_does_not_count_the_contents() {
PATCH_END
git apply $W/dbg.patch; cargo build --release --locked -p dui --bin dui > $OUT/logs/build-dbg.log 2>&1; cp target/release/dui $W/dui-dbg
git apply $W/fix.patch; cargo build --release --locked -p dui --bin dui > $OUT/logs/build-fix.log 2>&1; cp target/release/dui $W/dui-fix
wait $I || { tail -n 30 $OUT/logs/install.log; exit 1; }
cat > $W/ask.cjs <<'J'
const [port,w,h,out,...only]=process.argv.slice(2),fs=require('fs');const b='http://127.0.0.1:'+port,t0=Date.now();
const js=async(u,ms=45000)=>(await fetch(u,{signal:AbortSignal.timeout(ms)})).json();
const url=(key,screen,since)=>{const u=new URL(b+'/api/live');for(const [k,v] of Object.entries({run:key,screen,width:w,height:h,viewer:'m',...(since!==undefined&&{since})}))u.searchParams.set(k,v);return u};
(async()=>{const key=(await js(b+'/archive/runs.json'))[0].key;let list=only;
if(!list.length){const d=await js(url(key,'route:/'));list=(d.screens||[]).map(s=>s.screen)}
console.log('screens',list.length);const done={};
for(const screen of list){let since,last,t=Date.now();while(Date.now()-t<(+process.env.EACH||60000)){let d;try{d=await js(url(key,screen,since))}catch(e){last={condition:'no answer '+e};continue}
 since=d.revision;last=(d.screens||[]).find(s=>s.screen===screen)||last;if(last&&['current','failed','unbuilt','silent'].includes(last.condition))break}
 const f=screen.replace(/[^\w-]+/g,'_');if(last?.picture)fs.writeFileSync(`${out}/${f}.model.json`,Buffer.from(await (await fetch(b+'/api/live/model?number='+last.picture.number)).arrayBuffer()));
 done[screen]={file:f,...last};console.log(((Date.now()-t0)/1000).toFixed(0),screen,last?.condition,(last?.reason||'').slice(0,160));fs.writeFileSync(out+'/screens.json',JSON.stringify(done,null,1))}
process.exit()})().catch(e=>{console.log(String(e));process.exit(1)});

J
set +e; cd $W/app; P=5480; V=5980; mkdir -p $W/web; echo v > $W/web/index.html; : > $W/web/v.wasm; export EACH=90000
for v in dbg fix; do O=$OUT/$v; H=$W/home-$v; mkdir -p $O $H; L=$OUT/logs/$v; export DUI_TMP_PROOF=$O/proof.txt
 HOME=$H timeout 900 $W/dui-$v map . > $L-map.json 2> $L-map.err; echo "$v map $?"; run=$(python3 -I -c 'import json,sys;print(json.load(open(sys.argv[1]))["output"])' $L-map.json); : > $O/proof.txt
 HOME=$H setsid env -u CI node_modules/.bin/next dev -p $P -H localhost > $L-dev.log 2>&1 < /dev/null & D=$!
 curl -s -o /dev/null --retry 120 --retry-connrefused --retry-delay 1 -m 180 http://localhost:$P/
 HOME=$H DUI_GPUI_WEB_DIR=$W/web setsid $W/dui-$v serve "$run" --port $V --server http://localhost:$P > $L-serve.log 2>&1 < /dev/null & S=$!
 curl -s -o /dev/null --retry 60 --retry-connrefused --retry-delay 1 http://127.0.0.1:$V/
 node $W/ask.cjs $V 1440 920 $O route:/dashboard/default route:/dashboard/default-v1; kill -- -$S -$D 2>/dev/null; sleep 4; wc -l $O/proof.txt
done; true
