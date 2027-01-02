// Style and control writes that leave no mutation record.
import { missingBrowserApis, window } from '../host/sandbox.mjs';
import { observedRuleText } from '../host/node-type.mts';
import { recordDimensionWrite } from '../document/mutation-handles.mts';
import { noteStyleInputChange } from '../time/instant-host.mts';

// A style element's sheet is re-parsed from its text whenever the text changes, so the
// text is exactly its rules unless the sheet was changed afterwards through CSSOM. Those
// CSSOM writes are recorded here; such a sheet's serialization is its only record.
export const cssomModifiedSheets = new WeakSet();
export let scrollStyleRevision = 0;
export let controlStateRevision = 0;
export function noteControlStateChange() {
  noteStyleInputChange();
  controlStateRevision++;
}
function markCssomModified(sheet) {
  // A CSSOM write can start or change an animation without a mutation record,
  // so it advances the same clock document mutations do.
  noteStyleInputChange();
  if (sheet && typeof sheet === 'object') {
    cssomModifiedSheets.add(sheet);
    scrollStyleRevision++;
  }
}
function sheetOfRule(rule) {
  let current = rule;
  while (current && !current.parentStyleSheet && current.parentRule) current = current.parentRule;
  return current?.parentStyleSheet ?? null;
}

// The text a script gave for a rule. The CSSOM keeps only what jsdom understood of it: it
// drops properties that jsdom does not know and renames others to names no browser reads.
const ruleSources = new WeakMap();
function keepRuleSource(sheet, index, text) {
  const rule = sheet.cssRules?.[index];
  const source = String(text).trim();
  // CSS closes an open block at the end of the text, which would swallow the next rule here.
  const closed = source.endsWith('}') && source.split('{').length === source.split('}').length;
  if (rule && closed) ruleSources.set(rule, source);
}
function forgetRuleSource(rule) {
  for (let current = rule; current; current = current.parentRule) ruleSources.delete(current);
}
// The rule as its script wrote it, or its serialization when it was changed since.
export function ruleText(rule) {
  return ruleSources.get(rule) ?? observedRuleText(rule);
}

function patchCssomWrites(prototype, names, sheetOf, ruleOf) {
  if (!prototype) return;
  for (const name of names) {
    const descriptor = Object.getOwnPropertyDescriptor(prototype, name);
    if (descriptor && typeof descriptor.value === 'function') {
      const original = descriptor.value;
      Object.defineProperty(prototype, name, {
        ...descriptor,
        value(...args) {
          markCssomModified(sheetOf(this));
          forgetRuleSource(ruleOf(this));
          const result = original.apply(this, args);
          if (name === 'insertRule' && !ruleOf(this)) keepRuleSource(this, result, args[0]);
          if (name === 'setProperty') recordDimensionWrite(this, args[0], args[1]);
          return result;
        },
      });
    } else if (descriptor && typeof descriptor.set === 'function') {
      const originalSet = descriptor.set;
      Object.defineProperty(prototype, name, {
        ...descriptor,
        set(value) {
          markCssomModified(sheetOf(this));
          forgetRuleSource(ruleOf(this));
          originalSet.call(this, value);
        },
      });
    }
  }
}
export function installCssomWriteTracking() {
  const itself = (rule) => rule;
  try {
    patchCssomWrites(window.CSSStyleSheet?.prototype, ['insertRule', 'deleteRule', 'addRule', 'removeRule', 'replace', 'replaceSync'], (sheet) => sheet, () => null);
    patchCssomWrites(window.CSSStyleRule?.prototype, ['selectorText'], sheetOfRule, itself);
    patchCssomWrites(window.CSSGroupingRule?.prototype, ['insertRule', 'deleteRule'], sheetOfRule, itself);
    patchCssomWrites(window.CSSMediaRule?.prototype, ['insertRule', 'deleteRule'], sheetOfRule, itself);
    // A rule's style shares its classes with element inline styles; writes to an inline
    // style have no parent rule and mark nothing.
    const styleSheetOf = (style) => sheetOfRule(style?.parentRule);
    for (const prototype of [window.CSSStyleProperties?.prototype, window.CSSStyleDeclaration?.prototype]) {
      if (!prototype) continue;
      const setters = Object.getOwnPropertyNames(prototype)
        .filter((name) => typeof Object.getOwnPropertyDescriptor(prototype, name)?.set === 'function');
      patchCssomWrites(prototype, [...setters, 'setProperty', 'removeProperty'], styleSheetOf, (style) => style?.parentRule);
    }
  } catch (error) {
    missingBrowserApis.push(`CSSOM write tracking: ${error instanceof Error ? error.message : String(error)}`);
  }
}

// Form-control IDL state changes selector matching without any mutation record:
// property writes such as `input.checked = true` are not attribute writes. Patch the
// setters whose settled state the runtime records. A write that leaves the state
// unchanged cannot change matching, so it does not advance the clock.
export function installControlStateTracking() {
  try {
    const patchControlSetter = (prototype, name) => {
      if (!prototype) return;
      const descriptor = Object.getOwnPropertyDescriptor(prototype, name);
      if (!descriptor || typeof descriptor.set !== 'function' || typeof descriptor.get !== 'function') return;
      const originalSet = descriptor.set;
      const originalGet = descriptor.get;
      Object.defineProperty(prototype, name, {
        ...descriptor,
        set(value) {
          const before = originalGet.call(this);
          originalSet.call(this, value);
          if (!Object.is(originalGet.call(this), before)) {
            noteControlStateChange();
          }
        },
      });
    };
    const input = window.HTMLInputElement?.prototype;
    for (const name of ['checked', 'indeterminate', 'value']) {
      patchControlSetter(input, name);
    }
    patchControlSetter(window.HTMLTextAreaElement?.prototype, 'value');
    patchControlSetter(window.HTMLSelectElement?.prototype, 'selectedIndex');
    patchControlSetter(window.HTMLOptionElement?.prototype, 'selected');
  } catch (error) {
    missingBrowserApis.push(`control-state write tracking: ${error instanceof Error ? error.message : String(error)}`);
  }
}
