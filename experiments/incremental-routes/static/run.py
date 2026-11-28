"""Exercise the actual mounted card and sample full model/graph digests after each timed event."""
import argparse,json,os,subprocess,sys
from pathlib import Path
p=argparse.ArgumentParser()
p.add_argument('workspace',type=Path);p.add_argument('app',choices=['astro-paper','dui-site'])
p.add_argument('mode',choices=['full','shard']);p.add_argument('--edits',type=int,default=10)
p.add_argument('--label',default='')
args=p.parse_args()
w=args.workspace.resolve(); here=Path(__file__).resolve().parent
src=(w/'research/experiments/model-efficiency/trace/trace.mjs').read_text()
src=src.replace("const text=await this.text(),start=", "window.__modelUrl=this.url; const text=await this.text(),start=")
needle='   await sleep(150);'
assert src.count(needle)==1
src=src.replace("const logStart=traces.length;", "await page.evaluate(()=>{window.__duiRendered=[]});const logStart=traces.length;")
src=src.replace(needle,'''    const modelUrl = new URL(await page.evaluate(()=>window.__modelUrl));
   for(const key of [...modelUrl.searchParams.keys()])if(key!=='run')modelUrl.searchParams.delete(key);
   const snapshot=await fetch(modelUrl).then(r=>r.json());
   if(!snapshot.model || snapshot.revision!==wire?.revision)throw Error('missing matching snapshot '+snapshot.kind);
   const last=samples.at(-1);
   const digest=x=>crypto.createHash('sha256').update(JSON.stringify(x)).digest('hex');
   last.modelDigest=digest(snapshot.model);last.graphDigest=digest(snapshot.graph);
   last.components=snapshot.model.components.length;last.renders=await page.evaluate(()=>[...window.__duiRendered]);
   last.shard=tail.find(t=>t.kind==='route-shards')??null;
   await sleep(150);''')
(here/'generated-trace.mjs').write_text(src)
astro=args.app=='astro-paper'
out=w/'artifacts'/(args.app+'-'+args.mode+args.label)
cfg={'label':args.app+'-'+args.mode,'project':str(w/'fixtures'/args.app),'binary':str(w/'checkout/target/release/dui'),
     'file':'src/pages/index.astro' if astro else 'index.html',
     'needle':'Mingalaba' if astro else 'Make the code the single source of truth for development and UI.',
     'screen':'route:/','out':str(out),'widths':[1440,390],'edits':args.edits,'deadline':7000}
out.mkdir(exist_ok=True,parents=True)
config=out/'config.json';config.write_text(json.dumps(cfg))
env=dict(os.environ)
if args.mode=='shard':
    env.update(DUI_STATIC_SHARDS='1',DUI_STATIC_WORKER=str(here/'generated-worker.mts'))
subprocess.run(['node',here/'generated-trace.mjs',config],env=env,check=True)
