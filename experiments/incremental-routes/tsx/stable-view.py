from pathlib import Path
import sys
root=Path(sys.argv[1])
p=root/'crates/dui/src/viewer/hot_reload.rs'
s=p.read_text();key='                    let projection_ms = projection_started.elapsed()'
assert s.count(key)==1
p.write_text(s.replace(key, '''                    if patch["routeRenderMode"]=="shard" && !patch_has_changes(&graph_patch) {
                        patch["stableGraph"]=json!(true);
                    }
'''+key))
p=root/'apps/canvas/src/features/model/useSourceModelHotReload.ts'
s=p.read_text();a=s.index('          } else if (raw.kind === "patch" && raw.patch) {');b=s.index('            changed = true;',a)
needle='            archive = applySourceGraphPatch('
part=s[a:b];assert part.count(needle)==1
p.write_text(s[:a]+part.replace(needle,'''            if (!(raw.patch.stableGraph === true && raw.patch.routeRenderMode === "shard" && !raw.graphPatch))
              archive = applySourceGraphPatch(''')+s[b:])
