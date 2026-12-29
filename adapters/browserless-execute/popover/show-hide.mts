// Dispatch, focus and removal can synchronously call back into the same
// document. Recheck the live attributes after each cancelable step.
import { rules, popover as p } from "../worker-rules.mts";
import {
  type Host,
  documentState,
  elementState,
  mode,
  implementation,
  asWrapper,
} from "./state.mts";
import { add, remove, stack, flush, topmostPopoverAncestor } from "./top-layer.mts";
import { valid } from "./validity.mts";
import { queueToggle } from "./toggle-event.mts";
import { focusPopover } from "./focus.mts";
import { isShadowIncludingInclusiveDescendant } from "./tree.mts";

interface Options {
  throwExceptions?: boolean;
  source?: Element | null;
  focusPreviousElement?: boolean;
  fireEvents?: boolean;
}
function visibilityChanged(host: Host, element: HTMLElement) {
  implementation(element)?._invalidateSelectorState?.();
  host.markVisibilityChanged();
}

function hideUntil(
  host: Host,
  document: Document,
  endpoint: HTMLElement | null,
  kind: number,
  focusPreviousElement: boolean,
  fireEvents: boolean,
) {
  const closing = stack(document, kind, endpoint);
  const retained = new Set(stack(document, kind).slice(closing.length));
  for (const element of closing) hidePopover(host, element, { focusPreviousElement, fireEvents });
  for (const element of stack(document, kind)) {
    if (!retained.has(element)) hidePopover(host, element, { focusPreviousElement });
  }
}

export function hidePopover(
  host: Host,
  element: HTMLElement,
  {
    focusPreviousElement = false,
    fireEvents = false,
    throwExceptions = false,
    source = null,
  }: Options = {},
) {
  const { window } = host;
  element = asWrapper(element);
  if (!valid(window, element, true, null, throwExceptions)) return;
  const document = element.ownerDocument;
  const { doc } = documentState(document);
  const state = elementState(element);
  const outer = rules.dui_popover_start(doc, state.id);
  try {
    const events = fireEvents && !!outer;
    const close = rules.dui_popover_hide_stacks(doc, state.id);
    if (close & p.HINT) hideUntil(host, document, element, p.HINT, focusPreviousElement, events);
    if (close & p.AUTO) hideUntil(host, document, element, p.AUTO, focusPreviousElement, events);
    if (!valid(window, element, true, document, throwExceptions)) return;
    if (events) {
      element.dispatchEvent(
        new window.ToggleEvent("beforetoggle", { oldState: "open", newState: "closed", source }),
      );
      if (!valid(window, element, true, document, throwExceptions)) return;
    }
    remove(document, element, events);
    state.source = null;
    visibilityChanged(host, element);
    if (events) queueToggle(host, element, false, source);
    const previous = state.previous;
    state.previous = null;
    if (
      previous &&
      focusPreviousElement &&
      isShadowIncludingInclusiveDescendant(document.activeElement ?? document, element)
    ) {
      (previous as HTMLElement).focus?.();
    }
  } finally {
    rules.dui_popover_end(doc, false);
    flush(document);
  }
}
export function showPopover(
  host: Host,
  element: HTMLElement,
  { throwExceptions = false, source = null }: Options = {},
) {
  const { window } = host;
  element = asWrapper(element);
  source = asWrapper(source);
  const document = element.ownerDocument;
  const { doc } = documentState(document);
  if (!rules.dui_popover_start(doc, 0)) {
    if (throwExceptions)
      throw new window.DOMException(
        "A popover is already being shown or hidden.",
        "InvalidStateError",
      );
    return;
  }
  try {
    if (!valid(window, element, false, null, throwExceptions)) return;
    if (
      !element.dispatchEvent(
        new window.ToggleEvent("beforetoggle", {
          cancelable: true,
          oldState: "closed",
          newState: "open",
          source,
        }),
      )
    )
      return;
    if (!valid(window, element, false, document, throwExceptions)) return;
    const original = mode(element);
    let effective = original;
    let ancestorId = 0;
    let restore = false;
    if (original === p.AUTO || original === p.HINT) {
      const ancestor = topmostPopoverAncestor(element, source);
      ancestorId = ancestor ? elementState(ancestor).id : 0;
      effective = rules.dui_popover_effective(doc, original, ancestorId);
      hideUntil(host, document, ancestor, p.HINT, false, true);
      if (effective === p.AUTO) hideUntil(host, document, ancestor, p.AUTO, false, true);
      if (original !== mode(element)) {
        if (throwExceptions)
          throw new window.DOMException(
            "The popover attribute changed while the popover was being shown.",
            "InvalidStateError",
          );
        return;
      }
      if (!valid(window, element, false, document, throwExceptions)) return;
      restore = stack(document).length === 0;
    }
    const state = elementState(element);
    state.previous = null;
    const previous = document.activeElement;
    add(element, effective, ancestorId);
    visibilityChanged(host, element);
    state.source = source;
    focusPopover(element);
    if (restore && mode(element) !== p.NONE) state.previous = previous;
  } finally {
    rules.dui_popover_end(doc, true);
  }
  queueToggle(host, element, true, source);
}
