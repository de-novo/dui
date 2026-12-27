// Event handler content attributes, compiled and run in the document context.
import path from 'node:path';
import vm from 'node:vm';
import { recordThrown } from '../host/errors.mjs';
import { nodeTypeOf } from '../host/node-type.mts';
import { htmlPath } from '../host/options.mjs';
import { context, window } from '../host/sandbox.mjs';

// Event handler content attributes are input JavaScript, so the confined worker compiles
// and runs them instead of treating their effects as unknown. jsdom parses the attributes
// but, under `runScripts: "outside-only"`, never turns them into IDL event handlers. The
// compilation below follows the HTML handler shape: one `event` argument, the element as
// `this`, and the document/element scope chain. Compilation and execution stay inside the
// same vm context as every other document script.
const eventHandlerAttributes = new WeakMap();
function eventHandlerRecord(element) {
  let record = eventHandlerAttributes.get(element);
  if (!record) {
    record = new Map();
    eventHandlerAttributes.set(element, record);
  }
  return record;
}
function compileEventHandlerAttribute(element, attributeName) {
  if (nodeTypeOf(element) !== 1) return;
  const name = String(attributeName).toLowerCase();
  if (!name.startsWith('on') || name.length <= 2) return;
  const source = element.getAttribute(name);
  if (source === null) return;
  const record = eventHandlerRecord(element);
  const prior = record.get(name);
  if (prior?.source === source) return;
  const filename = `${path.resolve(htmlPath)}#${name}`;
  try {
    // HTML's event-handler scope chain includes the document and the target element.
    // `with` is required for that platform semantic; this is input execution, not a model.
    const handler = vm.runInContext(
      `(function(event){with(document){with(this){\n${source}\n}}})`,
      context,
      { filename },
    );
    element[name] = handler;
    record.set(name, { source, status: 'compiled' });
  } catch (error) {
    element[name] = null;
    record.set(name, { source, status: 'compile-error' });
    recordThrown(error, { type: 'event-handler-compile-error', attribute: name });
  }
}
function compileEventHandlerAttributes(element) {
  if (!element?.attributes) return;
  for (const attribute of element.attributes) compileEventHandlerAttribute(element, attribute.name);
}
function compileEventHandlerTree(rootNode) {
  if (nodeTypeOf(rootNode) !== 1) return;
  compileEventHandlerAttributes(rootNode);
  if (rootNode.querySelectorAll) {
    for (const element of rootNode.querySelectorAll('*')) compileEventHandlerAttributes(element);
  }
}
export function installEventHandlerAttributes() {
  for (const element of window.document.querySelectorAll('*')) compileEventHandlerAttributes(element);
  if (window.Element?.prototype) {
    const originalSetAttribute = window.Element.prototype.setAttribute;
    window.Element.prototype.setAttribute = function setAttribute(name, value) {
      const result = originalSetAttribute.call(this, name, value);
      compileEventHandlerAttribute(this, name);
      return result;
    };
    const originalRemoveAttribute = window.Element.prototype.removeAttribute;
    window.Element.prototype.removeAttribute = function removeAttribute(name) {
      const result = originalRemoveAttribute.call(this, name);
      const key = String(name).toLowerCase();
      if (key.startsWith('on')) {
        eventHandlerRecord(this).delete(key);
        try { this[key] = null; } catch { /* readonly platform objects keep their own behaviour */ }
      }
      return result;
    };
  }
  if (window.EventTarget?.prototype?.dispatchEvent) {
    const originalDispatchEvent = window.EventTarget.prototype.dispatchEvent;
    window.EventTarget.prototype.dispatchEvent = function dispatchEvent(event) {
      if (nodeTypeOf(this) === 1 && event?.type) compileEventHandlerAttribute(this, `on${event.type}`);
      return originalDispatchEvent.call(this, event);
    };
  }
  const eventHandlerObserver = new window.MutationObserver((records) => {
    for (const record of records) {
      for (const node of record.addedNodes) compileEventHandlerTree(node);
    }
  });
  eventHandlerObserver.observe(window.document, { childList: true, subtree: true });
}
