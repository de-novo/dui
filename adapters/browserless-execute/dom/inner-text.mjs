// innerText and outerText (HTML Standard §3.2.7).
import { rules, dom, putUnits } from '../worker-rules.mts';
import HTMLElement from 'jsdom/lib/generated/idl/HTMLElement.js';
import Text from 'jsdom/lib/generated/idl/Text.js';
import customElementReactions from 'jsdom/lib/jsdom/living/helpers/custom-elements.js';
import { window } from '../host/sandbox.mjs';
import {
  measurementBoxFor, nodeConnected, nodeDocument, recordMeasurementRead,
} from '../layout/box-lookups.mjs';
import { noteNonFiniteLayoutAnswer, unknownFrameAnswer } from '../layout/reads.mjs';

const { ceReactionsPreSteps, ceReactionsPostSteps } = customElementReactions;

// HTML Standard §3.2.7. The DOM engine does not implement innerText or
// outerText at all; without these definitions an assignment only creates an
// expando and the runtime silently mis-executes the document. The setter
// steps are implementable exactly because they depend on DOM state alone.
// The getter steps depend on rendering, so they are answered only where the
// available facts prove the outcome; anything else is an unresolved layout
// read, never a textContent stand-in.
const textNodeReplaceData = window.CharacterData.prototype.replaceData;
const nodeRemoveChild = window.Node.prototype.removeChild;
const nodeReplaceChild = window.Node.prototype.replaceChild;
const nodeFirstChild = Object.getOwnPropertyDescriptor(window.Node.prototype, 'firstChild').get;
const nodeNextSibling = Object.getOwnPropertyDescriptor(window.Node.prototype, 'nextSibling').get;
const nodePreviousSibling = Object.getOwnPropertyDescriptor(window.Node.prototype, 'previousSibling').get;
const nodeParent = Object.getOwnPropertyDescriptor(window.Node.prototype, 'parentNode').get;
const nodeTextContent = Object.getOwnPropertyDescriptor(window.Node.prototype, 'textContent').get;
const elementReplaceChildren = window.Element.prototype.replaceChildren;
const documentCreateTextNode = window.Document.prototype.createTextNode;
const documentCreateElementNS = window.Document.prototype.createElementNS;
const documentCreateDocumentFragment = window.Document.prototype.createDocumentFragment;
const HTML_NAMESPACE = 'http://www.w3.org/1999/xhtml';
// [LegacyNullToEmptyString] DOMString conversion: null becomes the empty
// string, symbols are a TypeError, everything else goes through String().
function legacyNullToEmptyString(value) {
  if (value === null) return '';
  if (typeof value === 'symbol') throw new window.TypeError('Cannot convert a Symbol value to a string');
  return String(value);
}
// The rendered text fragment for input given document, HTML Standard §3.2.7.
// Every U+000A LF, U+000D CR and CRLF pair produces exactly one br element;
// empty text runs never produce nodes.
function renderedTextFragment(input, document, outer = false) {
  const fragment = documentCreateDocumentFragment.call(document);
  putUnits(input);
  const count = rules.dui_text_split(outer);
  // A page may reenter either setter from appendChild. Snapshot the plan
  // before invoking any live DOM method or growing the worker memory.
  const runs = new Int32Array(rules.memory.buffer, rules.dui_text_runs(), count).slice();
  let start = 0;
  for (const end of runs) {
    fragment.appendChild(end < 0
      ? documentCreateElementNS.call(document, HTML_NAMESPACE, 'br')
      : documentCreateTextNode.call(document, input.slice(start, end)));
    start = Math.abs(end);
  }
  return fragment;
}
// Merge with the next text node, HTML Standard §3.2.7: append the next
// sibling's data at the end of node, then remove the next sibling.
function mergeWithNextTextNode(node) {
  const next = nodeNextSibling.call(node);
  if (!Text.is(next)) return;
  textNodeReplaceData.call(node, node.data.length, 0, next.data);
  nodeRemoveChild.call(nodeParent.call(next), next);
}
function requireHTMLElement(receiver) {
  if (!HTMLElement.is(receiver)) {
    throw new window.TypeError("Illegal invocation");
  }
  return receiver;
}
// The innerText and outerText getter steps are the "get the text" steps.
// Step 1 answers the descendant text content when the element is not being
// rendered. Disconnection is a synchronous DOM proof of that; a layout
// feedback box marked hidden is the only other proof available here. The
// rendered alternative needs computed white-space, text-transform, display
// and visibility facts for every descendant, none of which this runtime can
// prove, so a rendered element's text stays an unresolved layout read.
function elementTextGetterSteps(receiver, api) {
  const element = requireHTMLElement(receiver);
  // A page can override defaultView. Only read it for a connected, nonempty element.
  const children = !!nodeFirstChild.call(element);
  const connected = children && nodeConnected.call(element);
  const defaultView = connected && nodeDocument.call(element).defaultView;
  const answer = rules.dui_text_read(children, connected,
    !!defaultView, defaultView === window);
  if (answer === dom.TEXT_EMPTY) return '';
  if (answer === dom.TEXT_CONTENT) return nodeTextContent.call(element);
  if (answer === dom.TEXT_FRAME) return unknownFrameAnswer(element, api, '');
  const found = measurementBoxFor(element, false, api);
  if (rules.dui_text_measured(!!found.box?.hidden) === dom.TEXT_CONTENT) {
    recordMeasurementRead(element, api, found, undefined);
    return nodeTextContent.call(element);
  }
  recordMeasurementRead(element, api, {
    ...found,
    box: null,
    pendingReason: 'rendered-text-unproven',
  }, undefined);
  noteNonFiniteLayoutAnswer(element, api);
  return '';
}
// Set the inner text steps: replace all children with the rendered text
// fragment for the value.
function elementInnerTextSetterSteps(receiver, value) {
  const element = requireHTMLElement(receiver);
  const fragment = renderedTextFragment(legacyNullToEmptyString(value), nodeDocument.call(element));
  elementReplaceChildren.call(element, fragment);
}
function elementOuterTextSetterSteps(receiver, value) {
  const element = requireHTMLElement(receiver);
  const parent = nodeParent.call(element);
  if (parent === null) {
    throw new window.DOMException('outerText setter requires the element to have a parent', 'NoModificationAllowedError');
  }
  const next = nodeNextSibling.call(element);
  const previous = nodePreviousSibling.call(element);
  const fragment = renderedTextFragment(legacyNullToEmptyString(value), nodeDocument.call(element), true);
  nodeReplaceChild.call(parent, fragment, element);
  if (next !== null) {
    const before = nodePreviousSibling.call(next);
    if (Text.is(before)) mergeWithNextTextNode(before);
  }
  if (Text.is(previous)) mergeWithNextTextNode(previous);
}
/** Gives the elements of one window `innerText` and `outerText`. */
export function installInnerOuterText(target = window) {
  for (const api of ['innerText', 'outerText']) {
    const setter = api === 'innerText' ? elementInnerTextSetterSteps : elementOuterTextSetterSteps;
    Object.defineProperty(target.HTMLElement.prototype, api, {
      configurable: true,
      enumerable: true,
      get() {
        ceReactionsPreSteps();
        try {
          return elementTextGetterSteps(this, api);
        } finally {
          ceReactionsPostSteps();
        }
      },
      set(value) {
        ceReactionsPreSteps();
        try {
          setter(this, value);
        } finally {
          ceReactionsPostSteps();
        }
      },
    });
  }
}
