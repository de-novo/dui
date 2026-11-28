import assert from 'node:assert/strict';
import {test} from 'node:test';
import {buildNamedPlan} from './source-sheets.mjs';

const model = {components: [{root: {
  id: 'example', unresolvedStyle: [{syntax: 'class', text: 'sample'}],
  style: [{from: {location: {file: 'irrelevant.css'}}}],
}}]};

test('the winning declaration retains its own archive file, line and column', () => {
  const sheets = [
    {file: 'one.css', css: '.sample { color: red }\n'},
    {file: 'empty.css', css: ''},
    {file: 'two.css', css: '\uFEFF/* note */\r\n.sample {\r\n  color: blue;\r\n}'},
  ];
  const [winner] = buildNamedPlan(model, sheets).nodes[0].facts;
  assert.equal(winner.fields.declarations.value, 'blue');
  assert.deepEqual(winner.source.location, {file: 'two.css', line: 3, column: 3});
  const [reversed] = buildNamedPlan(model, sheets.toReversed()).nodes[0].facts;
  assert.equal(reversed.fields.declarations.value, 'red');
  assert.deepEqual(reversed.source.location, {file: 'one.css', line: 1, column: 11});
});

test('importance and layer order apply across named sheets', () => {
  const sheets = [
    {file: 'first.css', css: '@layer a, b;\n@layer a { .sample { color: red !important } }'},
    {file: 'last.css', css: '@layer b { .sample { color: blue !important } }'},
  ];
  const [winner] = buildNamedPlan(model, sheets).nodes[0].facts;
  assert.equal(winner.fields.declarations.value, 'red');
  assert.equal(winner.source.location.file, 'first.css');
  assert.equal(winner.source.location.line, 2);
});

test('unsupported winners and unhandled selectors retain their own source locations', () => {
  const plan = buildNamedPlan(model, [
    {file: 'one.css', css: '.sample { width: 3em; color: red }'},
    {file: 'two.css', css: 'html { font-size: 90% }\n.sample { width: 9vw !important }'},
  ]);
  assert.deepEqual(plan.losses, [
    {code: 'unsupported-selector-or-condition', expression: 'html',
      location: {file: 'two.css', line: 1, column: 1}},
    {code: 'unsupported-declaration', nodeId: 'example', property: 'width', value: '9vw',
      important: true, location: {file: 'two.css', line: 2, column: 11}},
  ]);
  assert.equal(plan.nodes[0].facts[0].fields.declarations.value, 'red');
});

test('missing and malformed sheets cannot acquire a file from node style metadata', () => {
  const [unknown] = buildNamedPlan(model, [{css: '.sample { color: green }'}]).nodes[0].facts;
  assert.ok(!Object.hasOwn(unknown.source.location, 'file'));
  assert.deepEqual(unknown.diagnostics, [{code: 'unknown-origin', location: unknown.source.location}]);
  assert.deepEqual(buildNamedPlan(model, [{file: 'other.css', css: '.another { color: blue }'}]).nodes, []);
  assert.throws(() => buildNamedPlan(model, [
    {file: 'open.css', css: '.sample {'},
    {file: 'close.css', css: 'color: blue }'},
  ]), {name: 'CssSyntaxError'});
});

test('image dimensions distinguish neutral fields, ancillary geometry and a missing draw', () => {
  const imageModel = structuredClone(model);
  imageModel.components[0].root.tag = 'img';
  const named = css => buildNamedPlan(imageModel, [{file: 'picture.css', css}]);
  const sized = named('.sample { width: 6em; object-fit: contain }');
  assert.equal(sized.nodes[0].image.style.width, '6em');
  assert.equal(sized.nodes[0].facts[0].fields.fit.value, 'contain');
  assert.equal(sized.losses[0].code, 'platform-specific-declaration');
  const onlyWidth = named('.sample { width: 6em }');
  assert.deepEqual(onlyWidth.nodes, []);
  assert.equal(onlyWidth.losses[0].code, 'unsupported-declaration');
});
