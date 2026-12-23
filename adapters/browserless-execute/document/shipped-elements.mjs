// Identity tests on elements that decide whether a runtime addition is accounted for.
import idlUtils from 'jsdom/lib/generated/idl/utils.js';
import { window } from '../host/sandbox.mjs';
import { elementProvenance, shippedPaths } from '../provenance/elements.mjs';

// The public shadowRoot accessor hides closed roots. Neither mode is in
// the light DOM serialized below, so neither can be counted as an empty box.
export function hasShadowTree(element) {
  return !!idlUtils.implForWrapper(element)?._shadowRoot;
}

export function directlyCreatedElement(element) {
  return elementProvenance.get(element)?.mechanism === 'createElement' &&
    element.ownerDocument === window.document && !shippedPaths.has(element) &&
    !hasShadowTree(element) && idlUtils.implForWrapper(element)?._isValue == null;
}
