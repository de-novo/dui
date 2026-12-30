set -eu
mkdir storage-comparison
cd storage-comparison
echo "{}" >package.json
npm install --prefix . --no-save --ignore-scripts playwright-core@1.56.1 pnpm@11.28.11
git init app
cd app
git fetch --depth=1 https://github.com/Whbbit1999/shadcn-vue-admin.git 8979c8e0b454b72071dde2d5d304e917ac142234
git checkout FETCH_HEAD
../node_modules/.bin/pnpm install --frozen-lockfile --ignore-scripts
VITE_SERVER_API_URL=http://127.0.0.1:4876 VITE_SERVER_API_PREFIX=/api ../node_modules/.bin/pnpm exec vite build
node_modules/.bin/vite preview --host 127.0.0.1 --port 4876 &
pid=$!
trap 'kill "$pid"' EXIT
sleep 2
cat > ../compare.cjs <<'JS'
const {chromium}=require('playwright-core'),fs=require('fs');
(async()=>{
const b=await chromium.launch({executablePath:process.env.CHROME,args:['--no-sandbox']});
console.log(b.version());
for(const fail of [false,true]){
const page=await b.newPage({viewport:{width:1440,height:920},reducedMotion:'reduce',colorScheme:'light'});
await page.route('**/*',r=>r.request().url().startsWith('http://127.0.0.1:4876/')?r.continue():r.abort());
await page.addInitScript(fail=>{
window.trace=[];
const Original=StorageEvent;
window.StorageEvent=class extends Original {constructor(type,init){if(init?.storageArea===localStorage){trace.push([init.key,init.oldValue,init.newValue]);if(fail)throw new TypeError('storageArea')}super(type,init)}}
},fail);
await page.goto('http://127.0.0.1:4876/settings/appearance');
await page.waitForTimeout(1800);
await page.addStyleTag({content:"*,*::before,*::after{transition:none!important;animation:none!important}"});
for(const step of ['load','dark','light']){
if(step!=='load'){let el=page.getByText(step,{exact:true}).first();if(await el.count())await el.click({timeout:2000}).catch(()=>{});else await page.getByText(new RegExp('^'+step+'$','i')).first().click({timeout:2000}).catch(()=>{});await page.waitForTimeout(700)}
const result=await page.evaluate(()=>({text:document.body.innerText,cls:document.documentElement.className,store:{...localStorage},trace,inputs:[...document.querySelectorAll('input,select,[aria-checked]')].map(e=>[e.value,e.checked,e.getAttribute('aria-checked')])}));
console.log(step,fail,result.trace,result.cls,result.text.slice(-350));
const target=process.env.OUT+'/'+step+fail;
fs.writeFileSync(target+'.json',JSON.stringify(result));await page.screenshot({path:target+'.png',animations:'disabled'});
}
await page.close()
}
await b.close()
})().catch(e=>{console.error(e);process.exit(1)})
JS
CHROME="$(which google-chrome)" node ../compare.cjs
