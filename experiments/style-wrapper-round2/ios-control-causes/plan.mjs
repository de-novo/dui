// Live registry extract and lower for control.edit and control.action.
// SwiftUI reads sourceDeclaration.values. UIKit reads plan.fields plus `fixed`
// for box and fontSize, which lowering drops. The box numbers are the neutral
// matrix fixture. They are not adjusted to a pixel delta.
// One plan-only row clears plan.fields.value after lower and leaves the source fact.
import { writeFileSync } from 'node:fs';
import { compile } from '../../platform-style-rules/registry.mjs';
import { rules } from '../../platform-style-rules/table.mjs';

const sourcePlatform = 'swiftui';
const targetPlatform = 'uikit';
const file = 'experiments/style-wrapper-round2/ios-control-causes/plan.mjs';
const registry = compile();
const editRow = rules.find((item) => item.id === 'control.edit');
const actionRow = rules.find((item) => item.id === 'control.action');
const editSource = editRow.platforms[sourcePlatform];
const editTarget = editRow.platforms[targetPlatform];
const actionSource = actionRow.platforms[sourcePlatform];
const actionTarget = actionRow.platforms[targetPlatform];
if (editSource.read !== 'TextField' || editTarget.draw !== 'text-field') throw new Error('control.edit registry changed');
if (actionSource.read !== 'Button' || actionTarget.draw !== 'button') throw new Error('control.action registry changed');
if (editRow.fields.join(',') !== 'value,hint,enabled') throw new Error('control.edit fields changed');
if (actionRow.fields.join(',') !== 'label,enabled,action') throw new Error('control.action fields changed');

const fieldBox = { x: 16, y: 16, width: 180, height: 34 };
const buttonBox = { x: 16, y: 16, width: 120, height: 36 };
const fontSize = 17;
const dropped = ['box', 'fontSize'];

function sourceLine() {
  const frames = new Error().stack.split('\n');
  const lines = [];
  for (const frame of frames) {
    const match = frame.match(/plan\.mjs:(\d+):\d+/);
    if (match) lines.push(Number(match[1]));
  }
  if (lines.length < 4) throw new Error(`short stack ${frames.join(' | ')}`);
  return lines[3];
}

function lower(meaning, sourceCell, targetCell, values) {
  const line = sourceLine();
  const location = { file, line, fixture: `${meaning}/${values.fixture}` };
  const fact = registry.extract({
    platform: sourcePlatform,
    operation: sourceCell.read,
    values,
    location,
  });
  if (fact.meaning !== meaning) throw new Error(`${values.fixture}: meaning ${fact.meaning}`);
  const plan = registry.lower(fact, targetPlatform);
  if (plan.operation !== targetCell.draw) throw new Error(`${values.fixture}: draw ${plan.operation}`);
  for (const field of fact.meaning === 'control.edit' ? ['value', 'hint', 'enabled'] : ['label', 'enabled', 'action']) {
    if (JSON.stringify(fact.fields[field]) !== JSON.stringify(values[field])) throw new Error(`${values.fixture}: extract changed ${field}`);
    if (JSON.stringify(plan.fields[field]) !== JSON.stringify(values[field])) throw new Error(`${values.fixture}: lower changed ${field}`);
  }
  for (const field of dropped) {
    if (Object.hasOwn(plan.fields, field)) throw new Error(`${values.fixture}: ${field} survived lowering`);
    if (!fact.diagnostics.some((item) => item.code === 'platform-specific-field' && item.field === field)) {
      throw new Error(`${values.fixture}: ${field} was not diagnosed`);
    }
  }
  if (Object.keys(plan.platformFields).length !== 0) throw new Error(`${values.fixture}: platform fields leaked`);
  const losses = Object.fromEntries(
    plan.diagnostics
      .filter((item) => item.code === 'check-platform-semantics')
      .map((item) => [item.platform, item.detail]),
  );
  if (losses[sourcePlatform] !== sourceCell.loss || losses[targetPlatform] !== targetCell.loss) {
    throw new Error(`${values.fixture}: losses ${JSON.stringify(losses)}`);
  }
  return { fact, plan, losses, location };
}

function fieldCase(id, role, value, hint, enabled) {
  const values = { fixture: id, value, hint, enabled, box: fieldBox, fontSize };
  const lowered = lower('control.edit', editSource, editTarget, values);
  delete values.fixture;
  return {
    id,
    meaning: 'control.edit',
    role,
    source: 'TextField',
    buttonModel: null,
    referenceStyle: 'roundedBorder',
    referenceIgnoresBoxHeight: true,
    candidateConstruction: 'UITextField roundedRect from plan.fields',
    sourceDeclaration: { platform: sourcePlatform, operation: editSource.read, values },
    consumed: Object.keys(lowered.fact.fields),
    dropped,
    fact: lowered.fact,
    plan: lowered.plan,
    fixed: { box: fieldBox, fontSize },
    column: {
      source: { read: editSource.read, draw: editSource.draw, loss: editSource.loss },
      target: { read: editTarget.read, draw: editTarget.draw, loss: editTarget.loss },
    },
    losses: lowered.losses,
    trace: [
      { step: 'compile', registry: 'experiments/platform-style-rules/registry.mjs', table: 'experiments/platform-style-rules/table.mjs' },
      { step: 'extract', platform: sourcePlatform, operation: editSource.read, location: lowered.location, kept: ['value', 'hint', 'enabled'], dropped },
      { step: 'lower', target: targetPlatform, operation: lowered.plan.operation, location: lowered.location, losses: lowered.losses },
    ],
    repeat: ['a', 'b'],
  };
}

function buttonCase(id, role, buttonModel, enabled) {
  if (buttonModel !== 'legacy-system' && buttonModel !== 'configuration-bordered') throw new Error(buttonModel);
  const values = { fixture: id, label: 'Save', enabled, action: 'save', box: buttonBox, fontSize };
  const lowered = lower('control.action', actionSource, actionTarget, values);
  delete values.fixture;
  return {
    id,
    meaning: 'control.action',
    role,
    source: 'Button',
    buttonModel,
    referenceStyle: 'bordered',
    referenceIgnoresBoxSize: true,
    candidateConstruction: buttonModel === 'legacy-system'
      ? 'UIButton(type: .system) with no assigned configuration'
      : 'UIButton(configuration: .bordered()) with title and font only',
    sourceDeclaration: { platform: sourcePlatform, operation: actionSource.read, values },
    consumed: Object.keys(lowered.fact.fields),
    dropped,
    fact: lowered.fact,
    plan: lowered.plan,
    fixed: { box: buttonBox, fontSize },
    column: {
      source: { read: actionSource.read, draw: actionSource.draw, loss: actionSource.loss },
      target: { read: actionTarget.read, draw: actionTarget.draw, loss: actionTarget.loss },
    },
    losses: lowered.losses,
    trace: [
      { step: 'compile', registry: 'experiments/platform-style-rules/registry.mjs', table: 'experiments/platform-style-rules/table.mjs' },
      { step: 'extract', platform: sourcePlatform, operation: actionSource.read, location: lowered.location, kept: ['label', 'enabled', 'action'], dropped },
      { step: 'lower', target: targetPlatform, operation: lowered.plan.operation, location: lowered.location, losses: lowered.losses },
      {
        step: 'button-construction',
        reference: 'SwiftUI Button .bordered, unchanged across candidate models',
        candidate: buttonModel,
        assignedInsets: false,
        assignedCornerRadius: false,
      },
    ],
    repeat: ['a', 'b'],
  };
}

function planOnly(base) {
  const item = structuredClone(base);
  item.id = 'field-plan-only-value';
  item.role = 'plan-only';
  const sourceValue = item.sourceDeclaration.values.value;
  const factValue = item.fact.fields.value;
  if (sourceValue !== 'Oak' || factValue !== 'Oak') throw new Error('plan-only source was not Oak');
  item.plan.fields.value = '';
  if (item.sourceDeclaration.values.value !== sourceValue) throw new Error('source value moved');
  if (item.fact.fields.value !== factValue) throw new Error('fact value moved');
  if (item.plan.fields.hint !== 'Species' || item.plan.fields.enabled !== true) throw new Error('plan-only changed more than value');
  if (JSON.stringify(item.fixed) !== JSON.stringify(base.fixed)) throw new Error('paint context moved');
  item.planOnly = {
    heldSource: true,
    sibling: base.id,
    emptySibling: 'field-placeholder',
    field: 'value',
    mutation: 'clear plan.fields.value after lower',
    sourceValue,
    planValue: item.plan.fields.value,
  };
  item.fact.source.location = {
    ...item.fact.source.location,
    fixture: 'control.edit/field-plan-only-value',
  };
  item.trace = [
    ...item.trace,
    {
      step: 'plan-only-mutation',
      field: 'value',
      isolates: 'sourceDeclaration.values and fact.fields',
      referenceInput: 'sourceDeclaration.values',
      candidateInput: 'plan.fields',
      paintContext: 'fixed copy of authored box and fontSize',
      location: item.fact.source.location,
    },
  ];
  return item;
}

const fieldValue = fieldCase('field-value', 'matrix', 'Oak', 'Species', true);
const fieldPlaceholder = fieldCase('field-placeholder', 'empty-text', '', 'Species', true);
const fieldEmpty = fieldCase('field-empty', 'empty-placeholder-and-text', '', '', true);
const cases = [
  fieldValue,
  fieldPlaceholder,
  fieldEmpty,
  planOnly(fieldValue),
  buttonCase('button-default-disabled', 'matrix', 'legacy-system', false),
  buttonCase('button-default-enabled', 'matrix', 'legacy-system', true),
  buttonCase('button-config-disabled', 'configuration', 'configuration-bordered', false),
  buttonCase('button-config-enabled', 'configuration', 'configuration-bordered', true),
];

const document = {
  viewports: [
    { width: 390, height: 844 },
    { width: 1440, height: 920 },
  ],
  region: { x: 0, y: 0, width: 360, height: 300 },
  plate: { x: 0, y: 0, width: 360, height: 180 },
  plateNote: 'The crop is the top-left 360×180, the same plate size as the inline text capture. It is not fitted to a measured delta. Whole plates use the full viewport.',
  scale: 1,
  background: '#ffffff',
  mismatch: 'a pixel counts above 20 when the max absolute RGB channel difference is greater than 20',
  nonblank: 'any channel below 250',
  referenceInput: 'sourceDeclaration.values',
  candidateInput: 'plan.fields plus fixed box and fontSize',
  construction: {
    swiftuiField: 'TextField hint and constant text, system font, roundedBorder, disabled from enabled, frame width only, padding origin',
    swiftuiButton: 'Button bordered, system font 17 on the label, disabled from enabled, padding origin, no frame size',
    uikitField: 'UITextField roundedRect, plan value hint and enabled, fixed box frame and fontSize',
    uikitButtonDefault: 'UIButton(type: .system), no configuration assigned, no inset or corner constants',
    uikitButtonConfiguration: 'UIButton.Configuration.bordered(), title and system font transformer only',
  },
  dispatch: {
    sendActions: 'UIControl.sendActions(for: .touchUpInside) after the bitmap, in this process',
    simulatedUserTouch: 'not sent; UITouch has no public initializer that sets a window, view, phase, or location',
    uiTestTap: 'XCUITest element tap, or a coordinate tap when the element is not hittable, in a separate test runner',
  },
  comparisons: [
    { id: 'clear-text', from: 'field-value', to: 'field-placeholder', isolates: 'value Oak versus empty, hint Species held' },
    { id: 'clear-placeholder', from: 'field-placeholder', to: 'field-empty', isolates: 'hint Species versus empty, value held empty' },
    { id: 'plan-value', from: 'field-value', to: 'field-plan-only-value', emptySibling: 'field-placeholder', isolates: 'plan value only' },
    { id: 'enabled-default', from: 'button-default-disabled', to: 'button-default-enabled', holds: ['fontSize', 'buttonModel'] },
    { id: 'enabled-config', from: 'button-config-disabled', to: 'button-config-enabled', holds: ['fontSize', 'buttonModel'] },
    { id: 'configuration-disabled', from: 'button-default-disabled', to: 'button-config-disabled', holds: ['enabled', 'fontSize', 'label'] },
    { id: 'configuration-enabled', from: 'button-default-enabled', to: 'button-config-enabled', holds: ['enabled', 'fontSize', 'label'] },
  ],
  cases,
};

const out = process.argv[2];
if (out) writeFileSync(out, `${JSON.stringify(document, null, 2)}\n`);
else process.stdout.write(`${JSON.stringify(document, null, 2)}\n`);
