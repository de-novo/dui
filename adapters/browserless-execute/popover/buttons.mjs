// What kind of button an element is, for focus and activation.
import formControlHelpers from 'jsdom/lib/jsdom/living/helpers/form-controls.js';
import { isHtmlElement } from './state.mjs';

export function isDisabledElement(element) {
  return formControlHelpers.isDisabled(element);
}
export function buttonTypeState(button) {
  const value = (button.getAttribute('type') ?? '').toLowerCase();
  return ['submit', 'reset', 'button'].includes(value) ? value : 'auto';
}
export function isSubmitButtonElement(element) {
  if (!isHtmlElement(element)) return false;
  if (element.localName === 'input') return element.type === 'submit' || element.type === 'image';
  if (element.localName !== 'button') return false;
  const state = buttonTypeState(element);
  return state === 'submit' ||
    (state === 'auto' && !element.hasAttribute('command') && !element.hasAttribute('commandfor') &&
      element.parentElement?.localName !== 'select');
}
export function isButtonElement(element) {
  if (!isHtmlElement(element)) return false;
  if (element.localName === 'button') return true;
  return element.localName === 'input' && ['submit', 'image', 'reset', 'button'].includes(element.type);
}
