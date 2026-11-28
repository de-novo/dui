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
