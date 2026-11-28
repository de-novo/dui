import assert from 'node:assert/strict';
import {test} from 'node:test';
import {rules} from './table.mjs';
import {compile} from './registry.mjs';

test('every registered read maps to the same meaning in every target',()=>{
  const registry=compile();
  for(const row of rules) for(const [platform, cell] of Object.entries(row.platforms)){
    const location={file:'sample',line:1};
    const values={ [row.fields[0]]: 'fixture', platformOnly:'opaque' };
    const fact=registry.extract({platform,operation:cell.read,values,location});
    assert.equal(fact.meaning,row.id);
    for(const [target,destination] of Object.entries(row.platforms)){
      const drawn=registry.lower(fact,target);
      assert.equal(drawn.operation,destination.draw);
      assert.deepEqual(drawn.fields,fact.fields);
      assert.equal(drawn.platformFields.platformOnly,platform===target?'opaque':undefined);
      assert.ok(drawn.diagnostics.every(d=>d.location===location));
    }
  }
});
test('unknown inputs and ambiguous rules fail explicitly',()=>{
  const registry=compile();
  assert.equal(registry.extract({platform:'web',operation:'custom-canvas'}).diagnostics[0].code,'unsupported-source-operation');
  assert.equal(registry.lower({meaning:'unmapped'},'web').diagnostics[0].code,'unsupported-target');
  assert.throws(()=>compile([rules[0],rules[0]]),/Duplicate/);
  assert.throws(()=>compile([rules[0],{...rules[0],id:'conflict'}]),/Ambiguous/);
});

test('nested overlays retain independent child clipping policies during Compose to View lowering', () => {
  const registry = compile();
  for (const [owner, childClip] of [['outer', 'bounds'], ['inner', 'visible']]) {
    const location = {file: 'Overlay.kt', owner};
    const fact = registry.extract({platform: 'compose', operation: 'Box', values: {childClip}, location});
    const target = registry.lower(fact, 'view');
    assert.equal(target.fields.childClip, childClip);
    assert.deepEqual(fact.source.location, location);
    assert.ok(!fact.diagnostics.some(d => d.code === 'platform-specific-field'));
  }
});

test('a platform column and a webview alias can be added with JSON alone', async () => {
  const {mkdtempSync, writeFileSync, rmSync} = await import('node:fs');
  const {tmpdir} = await import('node:os');
  const {join} = await import('node:path');
  const {pathToFileURL} = await import('node:url');
  const {loadRules} = await import('./table.mjs');
  const dir = mkdtempSync(join(tmpdir(),'mapping-data-'));
  try {
    const cells = Object.fromEntries(rules.map(row => [row.id,row.platforms.web]));
    writeFileSync(join(dir,'sample.json'), JSON.stringify({id:'sample', cells}));
    writeFileSync(join(dir,'sample-shell.json'), JSON.stringify({id:'sample-shell',reuse:'sample'}));
    const registry = compile(loadRules(pathToFileURL(dir+'/')));
    for (const cell of Object.values(cells)) {
      const fact = registry.extract({platform:'sample-shell',operation:cell.read});
      assert.equal(registry.lower(fact,'sample').operation,cell.draw);
    }
  } finally { rmSync(dir,{recursive:true,force:true}); }
});
