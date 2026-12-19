import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, mkdirSync, writeFileSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const worker = path.join(here, 'worker.mjs');

function runWorker({ script = '', body = '', head = '' }) {
  const temp = mkdtempSync(path.join(tmpdir(), 'dui-popover-runtime-'));
  const root = path.join(temp, 'root');
  mkdirSync(root, { recursive: true });
  const htmlPath = path.join(root, 'index.html');
  writeFileSync(
    htmlPath,
    `<!doctype html><html><head><meta charset="utf-8">${head}</head><body>${body}<script type="module">${script}</script></body></html>`,
  );
  const out = path.join(temp, 'result.json');
  const args = [
    '--experimental-vm-modules',
    '--battery-saver-mode',
    worker,
    '--html', htmlPath,
    '--base-url', 'https://generated.example/',
    '--root', root,
    '--out', out,
    '--width', '390',
    '--height', '844',
    '--fixed-now', '1700000000000',
    '--seed', '7',
    '--probe-global', '__probe',
  ];
  try {
    const run = spawnSync(process.execPath, args, { encoding: 'utf8', timeout: 30_000 });
    assert.equal(run.status, 0, `worker failed\nstdout:\n${run.stdout}\nstderr:\n${run.stderr}`);
    return { output: JSON.parse(readFileSync(out, 'utf8')) };
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
}

function findElement(node, id) {
  if (node?.kind !== 'element') return null;
  if (node.attributes?.id === id) return node;
  for (const child of node.children ?? []) {
    const found = findElement(child, id);
    if (found) return found;
  }
  return null;
}

test('popover methods drive selectors, user-agent style, toggle events, and serialization', () => {
  const body = `
    <button id="trigger" popovertarget="p">toggle</button>
    <main id="box"><div id="p" popover>popover</div></main>
    <div id="closed" popover>closed</div>
    <div id="plain">plain</div>
  `;
  const head = `<style>
    #p::before { color: rgb(1, 2, 3); }
    #p:popover-open::before { color: rgb(4, 5, 6); }
  </style>`;
  const script = `
    const p = document.getElementById('p');
    const trigger = document.getElementById('trigger');
    const events = [];
    const read = () => ({
      open: p.matches(':popover-open'),
      notOpen: p.matches(':not(:popover-open)'),
      isOpen: p.matches(':is(div:popover-open)'),
      child: p.matches('main > div:popover-open'),
      descendant: p.matches('body main div:popover-open'),
      nth: p.matches(':nth-child(1 of :popover-open)'),
      query: document.querySelectorAll('body main div:popover-open').length,
      has: document.getElementById('box').matches('main:has(> div:popover-open)'),
      display: getComputedStyle(p).display,
      pseudoColor: getComputedStyle(p, '::before').color,
    });
    for (const type of ['beforetoggle', 'toggle']) {
      p.addEventListener(type, (event) => events.push([
        type, event.oldState, event.newState, event.source?.id ?? null, p.matches(':popover-open'),
      ]));
    }
    window.__probe = { initial: read() };
    setTimeout(() => {
      p.showPopover();
      window.__probe.shown = read();
      setTimeout(() => {
        window.__probe.eventsAfterShow = events.slice();
        p.hidePopover();
        window.__probe.hidden = read();
        setTimeout(() => {
          window.__probe.eventsAfterHide = events.slice();
          trigger.click();
          window.__probe.clicked = read();
          setTimeout(() => {
            window.__probe.eventsFinal = events.slice();
          }, 0);
        }, 0);
      }, 0);
    }, 0);
  `;
  const { output } = runWorker({ body, head, script });
  assert.equal(output.completedWithoutFatalError, true);
  const probe = output.probe;
  assert.deepEqual(probe.initial, {
    open: false,
    notOpen: true,
    isOpen: false,
    child: false,
    descendant: false,
    nth: false,
    query: 0,
    has: false,
    display: 'none',
    pseudoColor: 'rgb(1, 2, 3)',
  });
  assert.deepEqual(probe.shown, {
    open: true,
    notOpen: false,
    isOpen: true,
    child: true,
    descendant: true,
    nth: true,
    query: 1,
    has: true,
    display: 'block',
    pseudoColor: 'rgb(4, 5, 6)',
  });
  assert.deepEqual(probe.hidden, {
    open: false,
    notOpen: true,
    isOpen: false,
    child: false,
    descendant: false,
    nth: false,
    query: 0,
    has: false,
    display: 'none',
    pseudoColor: 'rgb(1, 2, 3)',
  });
  assert.equal(probe.clicked.open, true);
  assert.equal(probe.clicked.display, 'block');
  assert.deepEqual(probe.eventsFinal, [
    ['beforetoggle', 'closed', 'open', null, false],
    ['toggle', 'closed', 'open', null, true],
    ['beforetoggle', 'open', 'closed', null, true],
    ['toggle', 'open', 'closed', null, false],
    ['beforetoggle', 'closed', 'open', 'trigger', false],
    ['toggle', 'closed', 'open', 'trigger', true],
  ]);
  assert.deepEqual(findElement(output.tree, 'p')?.popover, { open: true });
  assert.deepEqual(findElement(output.tree, 'closed')?.popover, { open: false });
  assert.equal(findElement(output.tree, 'plain')?.popover, undefined);
});

test('popover methods enforce validity and implement force, cancellation, and reflection', () => {
  const body = '<div id="p" popover>popover</div>';
  const script = `
    const p = document.getElementById('p');
    const result = {};
    const errorName = (callback) => {
      try {
        callback();
        return null;
      } catch (error) {
        return error.name;
      }
    };
    result.noPopover = errorName(() => document.createElement('div').showPopover());
    result.detached = errorName(() => {
      const element = document.createElement('div');
      element.popover = '';
      element.showPopover();
    });
    result.nullOptions = errorName(() => p.showPopover(null));
    result.badSource = errorName(() => p.showPopover({ source: document.createElementNS('http://www.w3.org/2000/svg', 'svg') }));
    result.undefinedSource = errorName(() => p.showPopover({ source: undefined }));
    result.openAfterUndefinedSource = p.matches(':popover-open');
    p.hidePopover();
    result.undefinedForce = p.togglePopover({ force: undefined });
    result.openAfterUndefinedForce = p.matches(':popover-open');
    p.hidePopover();
    p.showPopover();
    result.repeatShow = errorName(() => p.showPopover());
    result.openAfterRepeat = p.matches(':popover-open');
    result.forceFalse = p.togglePopover(false);
    result.closedAfterForceFalse = p.matches(':popover-open');
    result.forceFalseAgain = p.togglePopover(false);
    result.forceTrue = p.togglePopover(true);
    result.forceTrueAgain = p.togglePopover(true);
    result.defaultToggle = p.togglePopover();
    const canceler = (event) => event.preventDefault();
    p.addEventListener('beforetoggle', canceler, { once: true });
    p.showPopover();
    result.canceledOpen = p.matches(':popover-open');
    const invalid = document.createElement('div');
    invalid.setAttribute('popover', 'noise');
    result.invalidReflection = invalid.popover;
    invalid.popover = null;
    result.clearedReflection = [invalid.popover, invalid.hasAttribute('popover')];
    result.reflections = [p.popover, document.createElement('div').popover];
    window.__probe = result;
  `;
  const { output } = runWorker({ body, script });
  assert.equal(output.completedWithoutFatalError, true);
  assert.deepEqual(output.probe, {
    noPopover: 'NotSupportedError',
    detached: 'InvalidStateError',
    nullOptions: 'TypeError',
    badSource: 'TypeError',
    undefinedSource: null,
    openAfterUndefinedSource: true,
    undefinedForce: true,
    openAfterUndefinedForce: true,
    repeatShow: null,
    openAfterRepeat: true,
    forceFalse: false,
    closedAfterForceFalse: false,
    forceFalseAgain: false,
    forceTrue: true,
    forceTrueAgain: true,
    defaultToggle: false,
    canceledOpen: false,
    invalidReflection: 'manual',
    clearedReflection: [null, false],
    reflections: ['auto', null],
  });
});

test('popovertarget reflection and activation follow button and input rules', () => {
  const body = `
    <button id="toggle" popovertarget="p">toggle</button>
    <button id="show" popovertarget="p" popovertargetaction="show">show</button>
    <button id="hide" popovertarget="p" popovertargetaction="hide">hide</button>
    <input id="input-button" type="button" popovertarget="p" value="input">
    <form>
      <button id="submit" popovertarget="p">submit</button>
      <button id="form-button" type="button" popovertarget="p">form button</button>
    </form>
    <button id="disabled" disabled popovertarget="p">disabled</button>
    <div id="p" popover>popover</div>
  `;
  const script = `
    const $ = (id) => document.getElementById(id);
    const p = $('p');
    const result = {
      reflection: {
        toggle: $('toggle').popoverTargetElement?.id ?? null,
        submit: $('submit').popoverTargetElement?.id ?? null,
        disabled: $('disabled').popoverTargetElement?.id ?? null,
        actions: [$('toggle').popoverTargetAction, $('show').popoverTargetAction, $('hide').popoverTargetAction],
      },
    };
    const open = () => p.matches(':popover-open');
    $('toggle').click();
    result.toggleOpen = open();
    $('toggle').click();
    result.toggleClosed = open();
    $('show').click();
    $('show').click();
    result.repeatShow = open();
    $('hide').click();
    result.hidden = open();
    $('input-button').click();
    result.inputOpen = open();
    $('hide').click();
    $('submit').click();
    result.submitDidNotOpen = !open();
    $('form-button').click();
    result.formButtonOpen = open();
    $('hide').click();
    $('disabled').click();
    result.disabledDidNotOpen = !open();
    const explicit = document.createElement('section');
    explicit.id = 'explicit-target';
    document.body.append(explicit);
    $('toggle').popoverTargetElement = explicit;
    result.explicit = [$('toggle').getAttribute('popovertarget'), $('toggle').popoverTargetElement?.id ?? null];
    $('toggle').popoverTargetElement = null;
    result.explicitCleared = [$('toggle').getAttribute('popovertarget'), $('toggle').popoverTargetElement];
    window.__probe = result;
  `;
  const { output } = runWorker({ body, script });
  assert.equal(output.completedWithoutFatalError, true);
  assert.deepEqual(output.probe, {
    reflection: {
      toggle: 'p',
      submit: 'p',
      disabled: 'p',
      actions: ['toggle', 'show', 'hide'],
    },
    toggleOpen: true,
    toggleClosed: false,
    repeatShow: true,
    hidden: false,
    inputOpen: true,
    submitDidNotOpen: true,
    formButtonOpen: true,
    disabledDidNotOpen: true,
    explicit: ['', 'explicit-target'],
    explicitCleared: [null, null],
  });
});

test('auto, manual, and hint popovers close according to their relationships', () => {
  const body = `
    <div id="a" popover>a</div>
    <div id="b" popover>b</div>
    <div id="manual" popover="manual">manual</div>
    <div id="parent" popover>parent<div id="child" popover>child</div></div>
    <div id="auto-hint-parent" popover>auto hint parent<button id="hint-source" popovertarget="hint-child">hint</button></div>
    <div id="hint-child" popover="hint">hint child</div>
    <div id="hint-other" popover="hint">hint other</div>
  `;
  const script = `
    const $ = (id) => document.getElementById(id);
    const open = (id) => $(id).matches(':popover-open');
    const states = (ids) => Object.fromEntries(ids.map((id) => [id, open(id)]));
    const result = {};
    $('a').showPopover();
    $('b').showPopover();
    result.siblingAuto = states(['a', 'b']);
    $('manual').showPopover();
    result.manualIndependent = states(['a', 'b', 'manual']);
    $('b').hidePopover();
    $('manual').hidePopover();
    $('parent').showPopover();
    $('child').showPopover();
    result.nestedAuto = states(['parent', 'child']);
    $('a').showPopover();
    result.unrelatedAutoClosesStack = states(['a', 'parent', 'child']);
    $('a').hidePopover();
    $('auto-hint-parent').showPopover();
    $('hint-child').showPopover({ source: $('hint-source') });
    result.parentWithHint = states(['auto-hint-parent', 'hint-child']);
    $('hint-other').showPopover();
    result.secondHintReplacesFirstButKeepsAuto = states(['auto-hint-parent', 'hint-child', 'hint-other']);
    $('auto-hint-parent').hidePopover();
    result.hidingUnrelatedAutoKeepsHint = states(['auto-hint-parent', 'hint-other']);
    window.__probe = result;
  `;
  const { output } = runWorker({ body, script });
  assert.equal(output.completedWithoutFatalError, true);
  assert.deepEqual(output.probe, {
    siblingAuto: { a: false, b: true },
    manualIndependent: { a: false, b: true, manual: true },
    nestedAuto: { parent: true, child: true },
    unrelatedAutoClosesStack: { a: true, parent: false, child: false },
    parentWithHint: { 'auto-hint-parent': true, 'hint-child': true },
    secondHintReplacesFirstButKeepsAuto: {
      'auto-hint-parent': true,
      'hint-child': false,
      'hint-other': true,
    },
    hidingUnrelatedAutoKeepsHint: { 'auto-hint-parent': false, 'hint-other': true },
  });
});

test('removing a connected popover hides it without toggle events', () => {
  const body = '<div id="p" popover="manual">popover</div>';
  const script = `
    const p = document.getElementById('p');
    const events = [];
    for (const type of ['beforetoggle', 'toggle']) {
      p.addEventListener(type, (event) => events.push([type, event.oldState, event.newState]));
    }
    window.__probe = {};
    p.showPopover();
    setTimeout(() => {
      events.length = 0;
      p.remove();
      window.__probe.sync = {
        open: p.matches(':popover-open'),
        connected: p.isConnected,
        events: events.slice(),
      };
      setTimeout(() => {
        window.__probe.afterTask = events.slice();
      }, 0);
    }, 0);
  `;
  const { output } = runWorker({ body, script });
  assert.equal(output.completedWithoutFatalError, true);
  assert.deepEqual(output.probe, {
    sync: { open: false, connected: false, events: [] },
    afterTask: [],
  });
});

test('toggle events coalesce transitions that happen before the queued task', () => {
  const body = '<div id="p" popover>popover</div>';
  const script = `
    const p = document.getElementById('p');
    const events = [];
    for (const type of ['beforetoggle', 'toggle']) {
      p.addEventListener(type, (event) => events.push([type, event.oldState, event.newState]));
    }
    p.showPopover();
    p.hidePopover();
    window.__probe = { sync: events.slice() };
    setTimeout(() => {
      window.__probe.firstDrain = events.slice();
      p.showPopover();
      setTimeout(() => {
        events.length = 0;
        p.hidePopover();
        p.showPopover();
        window.__probe.reopenSync = events.slice();
        setTimeout(() => {
          window.__probe.reopenDrain = events.slice();
        }, 0);
      }, 0);
    }, 0);
  `;
  const { output } = runWorker({ body, script });
  assert.equal(output.completedWithoutFatalError, true);
  assert.deepEqual(output.probe, {
    sync: [
      ['beforetoggle', 'closed', 'open'],
      ['beforetoggle', 'open', 'closed'],
    ],
    firstDrain: [
      ['beforetoggle', 'closed', 'open'],
      ['beforetoggle', 'open', 'closed'],
      ['toggle', 'closed', 'closed'],
    ],
    reopenSync: [
      ['beforetoggle', 'open', 'closed'],
      ['beforetoggle', 'closed', 'open'],
    ],
    reopenDrain: [
      ['beforetoggle', 'open', 'closed'],
      ['beforetoggle', 'closed', 'open'],
      ['toggle', 'open', 'open'],
    ],
  });
});
