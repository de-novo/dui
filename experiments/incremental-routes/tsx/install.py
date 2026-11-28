"""Install a bounded experiment in a throwaway checkout of 0234313."""
import shutil, sys
from pathlib import Path
root=Path(sys.argv[1])
base=root/'crates/dui/src/viewer'
shutil.copy(Path(__file__).with_name('route_watch.rs'),base/'route_watch.rs')
with (root/'crates/dui-lang-typescript/src/lib.rs').open('a') as out:
    out.write('\n'.join(['',Path(__file__).with_name('literal_ast.rs').read_text()]))
with (base/'route_watch.rs').open('a') as out:
    out.write('\n'.join(['',Path(__file__).with_name('fast-literal.rs').read_text()]))
p=base/'hot_reload.rs';s=p.read_text()
s=s.replace('    let mut previous = archive_model;', '''    let mut previous = archive_model;
    let route_mode=std::env::var("DUI_ROUTE_MODE").unwrap_or_default();
    let mut experiment=RouteExperiment::default();
    if route_mode=="shard"||route_mode=="module"{experiment.init(&project,&previous);}
''')
anchor='''            match extract_current(
                &project,
                &entries,
                &mut cache,
                &mut roots,
                &changed,
                structure_changed,
                &mut astro_state,
            ) {'''
assert s.count(anchor)==1
s=s.replace(anchor,'''            let mut experiment_routes=None;
            let mut fallback=None;
            let attempt=if (route_mode=="shard"||route_mode=="module")&&!structure_changed{
                match if route_mode=="shard"{experiment.literal(&project,&changed,&previous)}else{experiment.update(&project,&changed,&previous)}{
                    Ok((m,stats,routes,components))=>{experiment_routes=Some((routes,components));Some(Ok((m,stats)))},
                    Err(reason)=>{fallback=Some(reason);None}
                }
            }else{None};
            let result=attempt.unwrap_or_else(||{
                if !route_mode.is_empty() {
                    cache=ParseCache::default();roots=dui_lang_typescript::WatchedEntries::default();
                }
                extract_current(&project,&entries,&mut cache,&mut roots,&changed,
                     structure_changed||!route_mode.is_empty(),&mut astro_state)
            });
            match result {''').replace('let (patch, model_changed) =\n                        diff_model(&previous, &model, 0, &changed, &stats.parsed);','''let (mut patch, model_changed) =
                        diff_model(&previous, &model, 0, &changed, &stats.parsed);
                    if (route_mode=="shard"||route_mode=="module") && experiment_routes.is_none(){experiment.init(&project,&model);}
                    if let Some((routes,components))=experiment_routes {
                        patch["routeRenderMode"]=json!("shard");
                        patch["affectedScreens"]=json!(routes);
                        patch["affectedComponents"]=json!(components);
                    } else {
                        patch["routeRenderMode"]=json!("full");
                        if let Some(reason)=fallback {patch["routeFallback"]=json!(reason);}
                    }''')
p.write_text(s+'\ninclude!("route_watch.rs");\n')
