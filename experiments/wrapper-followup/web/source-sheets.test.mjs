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
