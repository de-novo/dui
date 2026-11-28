"""Apply the research overlays to a disposable checkout of product 0234313."""
import sys
from pathlib import Path
from shutil import copyfile
root=Path(sys.argv[1]).resolve()
here=Path(__file__).resolve().parent
def replace(path, before, after):
    s=path.read_text()
    assert s.count(before)==1, before
    path.write_text(s.replace(before,after))
html=root/'crates/dui-lang-html/src/lib.rs'
with html.open('a') as f:f.write('\n'+(here/'html.rs').read_text())
hot=root/'crates/dui/src/viewer/hot_reload.rs'
copyfile(here/'shards.rs',hot.with_name('route_shards.rs'))
replace(hot,'use crate::tsx_map;', '#[path="route_shards.rs"] mod route_shards;\nuse crate::tsx_map;')
replace(hot,'    let mut previous = archive_model;', '''    let mut previous = archive_model;
    let mut shards = std::env::var_os("DUI_STATIC_SHARDS").map(|_|route_shards::Shards::new(&project,&previous));''')
replace(hot,'            match extract_current(\n                &project,','''            let partial = if structure_changed {None} else {shards.as_mut().and_then(|s|s.run(&project,&entries,&changed,&previous,astro_state.as_ref()))};
            let is_partial=partial.is_some();
            match partial.map(Ok).unwrap_or_else(||extract_current(
                &project,''')
replace(hot,'                &mut astro_state,\n            ) {','''                &mut astro_state,
            )) {''')
replace(hot,'                    let model = Arc::new(model);\n                    let extraction_ms', '''                    if !is_partial && shards.is_some(){shards=Some(route_shards::Shards::new(&project,&model));}
                    let model = Arc::new(model);
                    let extraction_ms''')
# Reuse exact production parser / location / source reconciliation functions.
src=(root/'adapters/vite/astro-model.mts').read_text()
def cut(a,b):return src[src.index(a):src.index(b)]
worker='\n'.join([cut('import { createHash','function cmp('),cut('type HtmlNode =','function walkFiles('),
                   cut('function sha(','function htmlRoute('),cut('function dynamicScore(','const htmlFiles ='),
                   cut('type SourceSnapshot','function readSourceState('),cut('function frontmatterEnd(','const routeSet ='),
                   cut('function visibleBodyChildren(','for (const row of pageRows) {\n  const htmlRel'),
                   (here/'worker.mjs').read_text()])
(here/'generated-worker.mts').write_text(worker)

replace(hot,'                    let (patch, model_changed) =\n                        diff_model(&previous, &model, 0, &changed, &stats.parsed);','''                    let (mut patch, model_changed) =
                        diff_model(&previous, &model, 0, &changed, &stats.parsed);
                    if is_partial {patch["routeRenderMode"]=json!("shard");}''')
