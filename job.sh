set -euo pipefail
rustup target add wasm32-unknown-unknown
cargo run --locked -p dui-check -- gpui-style
npm run build:native-map
export CARGO_TARGET_DIR="$PWD/target"
export BASE="$PWD/target/previous"
mkdir -p "$BASE"
git fetch --depth=1 origin c252fd1206a2eeb2acbf57dcc9b4fd463161c37a
git archive FETCH_HEAD adapters/native-map scripts/platforms/convert-motion.mts scripts/platforms/convert.mjs schemas/source-model.v1.schema.json |tar -x -C "$BASE"
ln -s "$PWD/rules" "$BASE/rules"
node --input-type=module <<'JS'
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const before=await import(process.env.BASE+'/scripts/platforms/convert-motion.mts');
const after=await import('./adapters/native-map/offline-styles.mts');
for(const name of ['flutter-routes','flutter-physics','android-vectors']){
 const {rows}=JSON.parse(readFileSync('fixtures/native-motion/'+name+'.json'));
 const android=name==='android-vectors';
 const from={syntax:android?'theme':'modifier',text:android?'animated-vector':'sample',location:{file:'a',line:1,column:1,start:0,end:android?15:6}};
 for(const row of rows){
 const facts=(row.facts??[row.fact]).map(f=>({from,platform:android?'Android':'Flutter',...f}));
 const args=[facts,{target:android?'vector':'card'}];
 const old=before.convertMotion(...args);
 assert.deepStrictEqual(after.convertMotion(...args),old);
 if(JSON.stringify(old.animations)!==JSON.stringify(row.animations)) console.log("checking stored fields",row.name);
 }
 console.log(name,rows.length);
}
JS
cargo test --locked -p dui-native-map --example native-map-tools -- platform_proofs::routes:: --test-threads=2
cargo test --locked -p dui-native-map --example native-map-tools -- the_scroll_caller_keeps_track_ownership
