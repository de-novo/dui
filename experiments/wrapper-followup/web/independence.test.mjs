import assert from 'node:assert/strict';
import test from 'node:test';
import {randomUUID} from 'node:crypto';
import {buildPlan} from './wrapper.mjs';

test('renaming class, component, asset and paths preserves semantics with new authored values', () => {
  for (const span of [3,4,7]) {
    const seed = 'arbitrary-'+randomUUID();
    const filename = seed+'/input.css';
    const node = {id:seed,tag:'img',props:{src:{value:'./'+seed+'.png'}},
      unresolvedStyle:[{syntax:'class',text:seed}],
      style:[{from:{location:{file:filename}}}]};
    const css = '.'+seed+' {grid-column:span '+span+'; object-fit:contain; margin-left:'+span+'px; padding-top:'+span+'px}';
    const plan = buildPlan({components:[{root:node}]},css,{['./'+seed+'.png']:'archive-input'});
    const values=Object.assign({},...plan.nodes[0].facts.map(f=>f.fields));
    assert.equal(values.spans.value,'span '+span);
    assert.equal(values.fit.value,'contain');
    assert.equal(values.value.value,span+'px');
    assert.equal(values.declarations.value,span+'px');
    assert.equal(plan.nodes[0].image.src,'archive-input');
    assert.ok(plan.nodes[0].facts.every(f=>f.source.location.file===filename));
  }
});
