// Whether a popover may be shown or hidden now (HTML §6.12, check popover validity).
import idlUtils from 'jsdom/lib/generated/idl/utils.js';
import { elementState, popoverAttributeState } from './state.mjs';

export function validityException(window, name, message) {
  return new window.DOMException(message, name);
}
export function checkPopoverValidity(window, element, expectedToBeShowing, expectedDocument) {
  if (popoverAttributeState(element) === null) {
    throw validityException(window, 'NotSupportedError', 'The element does not have a popover attribute.');
  }
  const showing = elementState(element).visibility === 'showing';
  if ((expectedToBeShowing && !showing) || (!expectedToBeShowing && showing)) return false;
  if (!expectedToBeShowing && !element.isConnected) {
    throw validityException(window, 'InvalidStateError', 'The popover element is not connected.');
  }
  if (expectedDocument !== null && element.ownerDocument !== expectedDocument) {
    throw validityException(window, 'InvalidStateError', 'The popover document changed.');
  }
  const impl = idlUtils.tryImplForWrapper(element);
  if (element.localName === 'dialog' && impl?._isModal === true) {
    throw validityException(window, 'InvalidStateError', 'A modal dialog cannot be shown as a popover.');
  }
  if (element.ownerDocument.fullscreenElement === element) {
    throw validityException(window, 'InvalidStateError', 'A fullscreen element cannot be shown as a popover.');
  }
  return true;
}
export function validityResult(window, element, expectedToBeShowing, expectedDocument) {
  try {
    return checkPopoverValidity(window, element, expectedToBeShowing, expectedDocument);
  } catch (error) {
    return error;
  }
}
export function isDomException(window, value) {
  return value instanceof window.DOMException;
}
