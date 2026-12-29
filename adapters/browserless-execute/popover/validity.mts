import { type Realm, elementState, mode, implementation } from "./state.mts";
import { rules, popover as p, popoverErrors } from "../worker-rules.mts";
export function checkPopoverValidity(
  window: Realm,
  element: HTMLElement,
  expected: boolean,
  document: Document | null,
) {
  const present = mode(element) !== p.NONE;
  const showing = present && elementState(element).showing;
  const inspect = present && showing === expected;
  const code = rules.dui_popover_valid(
    present,
    showing,
    expected,
    !inspect || expected || element.isConnected,
    !inspect || document === null || element.ownerDocument === document,
    inspect && element.localName === "dialog" && implementation(element)?._isModal === true,
    inspect && element.ownerDocument.fullscreenElement === element,
  );
  if (code === p.SKIP) return false;
  if (code === p.VALID) return true;
  throw new window.DOMException(
    popoverErrors[code],
    code === p.MISSING ? "NotSupportedError" : "InvalidStateError",
  );
}
export function valid(
  window: Realm,
  element: HTMLElement,
  expected: boolean,
  document: Document | null,
  throwExceptions: boolean,
) {
  try {
    return checkPopoverValidity(window, element, expected, document);
  } catch (error) {
    if (throwExceptions && error instanceof window.DOMException) throw error;
    return false;
  }
}
