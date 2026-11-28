"""Reuse the graph after a local static text edit whose graph inputs are identical."""
from pathlib import Path
import sys
p=Path(sys.argv[1])/'crates/dui/src/viewer/hot_reload.rs';s=p.read_text()
a=s.index('                    let projection = projected_state(&inner, &model, &entries);',s.index('let projection_started'))
b=s.index('                    let projection_ms',a)
s=s[:a]+'''                    let same_graph = is_partial && std::env::var_os("DUI_STATIC_GRAPH").is_some()
                        && previous.edges == model.edges && previous.screens == model.screens
                        && previous.diagnostics == model.diagnostics;
                    let graph_change = if same_graph {None} else {
                        let projection=projected_state(&inner,&model,&entries);
                        let patch=diff_graph(&state_nodes(&inner),&state_edges(&inner),&state_discovery(&inner),
                            &projection.nodes,&projection.edges,&projection.discovery);
                        Some((projection,patch))
                    };
'''+s[b:]
a=s.index('                        state.nodes = projection.nodes;',a);b=s.index('                        if model_changed',a)
s=s[:a]+'''                        if let Some((projection,graph_patch))=graph_change {
                            state.nodes=projection.nodes;
                            state.edges=projection.edges;
                            state.discovery=projection.discovery;
                            state.graph_patch=patch_has_changes(&graph_patch).then_some(graph_patch);
                        }else{state.graph_patch=None;}
'''+s[b:]
a=s.index('                        state.graph_patch = patch_has_changes(&graph_patch).then_some(graph_patch);',a)
s=s[:a]+s[a:].replace('                        state.graph_patch = patch_has_changes(&graph_patch).then_some(graph_patch);','',1)
s=s.replace('"projectionMs":projection_ms,','"projectionMs":projection_ms, "reusedGraph":same_graph,')
p.write_text(s)
