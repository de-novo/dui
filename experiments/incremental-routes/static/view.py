"""Preserve the canvas archive object if a checked static route edit leaves graph inputs equal."""
from pathlib import Path
import sys
root=Path(sys.argv[1]);hot=root/'crates/dui/src/viewer/hot_reload.rs'
s=hot.read_text();name='                    let graph_change = if same_graph'
assert name in s
hot.write_text(s.replace(name, '''                    if same_graph && std::env::var_os("DUI_STATIC_GRAPH_VIEW").is_some() {
                        patch["stableGraph"]=json!(true);
                    }
'''+name,1))
view=root/'apps/canvas/src/features/model/useSourceModelHotReload.ts'
s=view.read_text()
name='''            archive = applySourceGraphPatch(
              archive,
              (raw.graphPatch ?? {}) as SourceGraphPatch,'''
assert s.count(name)==1
view.write_text(s.replace(name, '''            if (!(raw.patch.stableGraph && !raw.graphPatch)) archive = applySourceGraphPatch(
              archive,
              (raw.graphPatch ?? {}) as SourceGraphPatch,'''))
