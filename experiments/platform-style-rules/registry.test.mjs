import assert from 'node:assert/strict';
import {test} from 'node:test';
import {rules} from './table.mjs';
import {compile} from './registry.mjs';

function checkLowered(registry, fact, target, cell) {
  const plan = registry.lower(fact, target);
  const location = fact.source.location;
  assert.ok(plan.diagnostics.every(diagnostic => diagnostic.location === location));
  if (cell.draw === 'unsupported') {
    assert.equal(plan.operation, undefined);
    assert.ok(plan.diagnostics.some(diagnostic =>
      diagnostic.code === 'unsupported-target-operation' && diagnostic.target === target &&
      diagnostic.meaning === fact.meaning && diagnostic.detail === cell.loss));
    return;
  }
  assert.equal(plan.operation, cell.draw);
  assert.deepEqual(plan.fields, fact.fields);
  assert.deepEqual(plan.platformFields, fact.source.platform === target ? fact.source.residual : {});
}

test('every registered read maps to the same meaning in every target',()=>{
  const registry=compile();
  for(const row of rules) for(const [platform, cell] of Object.entries(row.platforms)){
    const location={file:'sample',line:1};
    const values={ [row.fields[0]]: 'fixture', platformOnly:'opaque' };
    const fact=registry.extract({platform,operation:cell.read,values,location});
    assert.equal(fact.meaning,row.id);
    for(const [target,destination] of Object.entries(row.platforms)){
      checkLowered(registry, fact, target, destination);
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

test('raw CSS declarations require a conversion for targets that do not accept them', () => {
  const registry = compile();
  const location = {file: 'example.css', line: 3, column: 7};
  const declaration = {property: 'object-fit', value: 'contain', important: true};
  const fact = registry.extract({platform:'web',operation:'img',values:{fit:declaration},location});
  assert.deepEqual(fact.source.cssDeclarationFields, ['fit']);
  assert.deepEqual(registry.lower(fact, 'web').fields.fit, declaration);
  const historical = structuredClone(fact);
  delete historical.source.cssDeclarationFields;
  for (const target of ['swiftui', 'view', 'appkit']) {
    const plan = registry.lower(historical, target);
    assert.equal(plan.operation, undefined);
    assert.ok(plan.diagnostics.some(d => d.code === 'unconverted-css-declaration'
      && d.field === 'fit' && d.target === target && d.location === historical.source.location));
  }
  const typed = registry.extract({platform:'web',operation:'img',values:{fit:'contain'},location});
  assert.equal(registry.lower(typed, 'swiftui').fields.fit, 'contain');
  const archived = [
    ['css-length', {value:{property:'padding-top', value:'2em', important:false}}],
    ['display:grid', {
      tracks:{property:'grid-template-columns', value:'1fr 2fr', important:false},
      spans:{property:'grid-column', value:'span 2', important:false},
    }],
    ['cascade', {declarations:{property:'display', value:'grid', important:true}}],
  ];
  for (const [operation, values] of archived) {
    const item = registry.extract({platform:'web', operation, values, location});
    assert.deepEqual(registry.lower(item, 'web').fields, values);
    const withheld = registry.lower(item, 'appkit');
    assert.equal(withheld.operation, undefined);
    assert.deepEqual(withheld.diagnostics.map(entry => entry.field), Object.keys(values));
  }
  const row = rules.find(row => row.id === 'image.fit');
  const web = {...row.platforms.web, cssDeclarationFields: ['misspelt']};
  assert.throws(() => compile([{...row, platforms:{web}}]), /Unregistered CSS declaration field/);
});

test('lowering preserves unresolved source locations and residual diagnostics', () => {
  const registry = compile();
  const location = {file: 'scene.css', line: 4};
  const unresolved = registry.extract({platform: 'web', operation: 'custom-draw', location});
  assert.deepEqual(registry.lower(unresolved, 'uikit'), unresolved);
  const fact = registry.extract({
    platform: 'web', operation: 'css-length', values: {customValue: 'dynamic'}, location,
  });
  for (const target of ['unregistered-platform', 'constructor']) {
    assert.deepEqual(registry.lower(fact, target), {
      diagnostics: [...fact.diagnostics, {code: 'unsupported-target', target, location}],
    });
  }
  const incomplete = registry.lower({meaning: fact.meaning}, 'uikit');
  assert.equal(incomplete.operation, undefined);
  assert.equal(incomplete.diagnostics[0].code, 'unknown-source-platform');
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
    cells['image.fit'] = {...cells['image.fit'], draw: 'unsupported', loss: 'No image sampler'};
    writeFileSync(join(dir,'sample.json'), JSON.stringify({id:'sample', cells}));
    writeFileSync(join(dir,'sample-shell.json'), JSON.stringify({id:'sample-shell',reuse:'sample'}));
    const registry = compile(loadRules(pathToFileURL(dir+'/')));
    for (const cell of Object.values(cells)) {
      const location = {file:'sample.ui',line:1};
      const fact = registry.extract({platform:'sample-shell',operation:cell.read,location});
      checkLowered(registry, fact, 'sample', cell);
    }
  } finally { rmSync(dir,{recursive:true,force:true}); }
});

test('the default registry activates desktop columns, unsupported draws, web aliases and CSS declaration boundaries', () => {
  const registry = compile();
  const desktop = ['electron', 'gpui', 'gtk', 'tauri', 'winui', 'wpf'];
  for (const row of rules) {
    for (const id of desktop) assert.ok(row.platforms[id], row.id + '/' + id);
    const location = {file: 'sample.html', line: 1};
    const fact = registry.extract({platform:'web', operation:row.platforms.web.read, location});
    for (const id of desktop) checkLowered(registry, fact, id, row.platforms[id]);
    for (const webview of ['electron', 'tauri']) assert.deepEqual(row.platforms[webview], row.platforms.web);
  }
  const unsupported = [
    ['gpui', 'control.edit'],
    ['gpui', 'control.action'],
    ['gpui', 'navigation.destination'],
    ['gtk', 'navigation.destination'],
  ];
  for (const [platform, meaning] of unsupported) {
    const row = rules.find(row => row.id === meaning);
    const cell = row.platforms[platform];
    assert.equal(cell.draw, 'unsupported');
    const location = {file: 'sample.ui', line: 2};
    const fact = registry.extract({platform, operation:cell.read, location});
    checkLowered(registry, fact, platform, cell);
    assert.equal(registry.lower(fact, 'web').operation, row.platforms.web.draw);
  }
  const location = {file: 'example.css', line: 3, column: 7};
  const declaration = {property:'object-fit', value:'cover', important:false};
  const fit = rules.find(row => row.id === 'image.fit');
  const raw = registry.extract({platform:'web', operation:fit.platforms.web.read, values:{fit:declaration}, location});
  assert.deepEqual(raw.source.cssDeclarationFields, ['fit']);
  for (const alias of ['web', 'electron', 'tauri']) {
    const plan = registry.lower(raw, alias);
    assert.equal(plan.operation, fit.platforms[alias].draw);
    assert.deepEqual(plan.fields.fit, declaration);
  }
  for (const target of ['gpui', 'gtk', 'winui', 'wpf']) {
    const plan = registry.lower(raw, target);
    assert.equal(plan.operation, undefined);
    assert.ok(plan.diagnostics.some(d => d.code === 'unconverted-css-declaration' && d.field === 'fit' && d.target === target && d.location === location));
  }
  const typed = registry.extract({platform:'web', operation:'img', values:{fit:'cover'}, location});
  assert.equal(registry.lower(typed, 'gpui').operation, 'fit-image');
  assert.equal(registry.lower(typed, 'gpui').fields.fit, 'cover');
  const archived = [
    ['css-length', {value:{property:'padding-top', value:'2em', important:false}}],
    ['display:grid', {
      tracks:{property:'grid-template-columns', value:'1fr 2fr', important:false},
      spans:{property:'grid-column', value:'span 2', important:false},
    }],
    ['cascade', {declarations:{property:'display', value:'grid', important:true}}],
  ];
  for (const [operation, values] of archived) {
    const item = registry.extract({platform:'web', operation, values, location});
    assert.deepEqual(registry.lower(item, 'electron').fields, values);
    assert.deepEqual(registry.lower(item, 'tauri').fields, values);
    const withheld = registry.lower(item, 'wpf');
    assert.equal(withheld.operation, undefined);
    assert.deepEqual(withheld.diagnostics.map(entry => entry.field), Object.keys(values));
  }
});
