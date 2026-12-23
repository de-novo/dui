// Where the focus goes when a popover opens (HTML §6.12, popover focusing steps).
import { isDisabledElement } from './buttons.mjs';
import { isHtmlElement } from './state.mjs';
import { firstDescendantElement } from './tree.mjs';

function focusableCandidate(element) {
  if (!isHtmlElement(element)) return false;
  if (['input', 'select', 'textarea', 'button'].includes(element.localName)) return !isDisabledElement(element);
  if (element.localName === 'a' && element.hasAttribute('href')) return true;
  if (element.localName === 'summary') return true;
  if (element.hasAttribute('contenteditable')) return true;
  const tabIndex = Number.parseInt(element.getAttribute('tabindex') ?? '', 10);
  return Number.isFinite(tabIndex);
}
function dialogFocus(element) {
  const control = firstDescendantElement(element, focusableCandidate) ?? element;
  control.focus?.();
}
export function popoverFocusingSteps(element) {
  if (element.localName === 'dialog') {
    dialogFocus(element);
    return;
  }
  if (element.hasAttribute('autofocus')) {
    element.focus?.();
    return;
  }
  const control = firstDescendantElement(element, (candidate) => candidate.hasAttribute('autofocus'));
  control?.focus?.();
}
export function focusedDomAnchor(document) {
  return document.activeElement ?? document;
}
