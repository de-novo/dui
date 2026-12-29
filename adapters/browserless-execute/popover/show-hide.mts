// Dispatch, focus and removal can synchronously call back into the same
// document. Recheck the live attributes after each cancelable step.
import { rules, popover as p, popoverErrors, popoverExceptions } from "../worker-rules.mts";
import {
  type Host,
  documentState,
  elementState,
  mode,
  implementation,
  asWrapper,
} from "./state.mts";
import { add, remove, sweep, topmostPopoverAncestor } from "./top-layer.mts";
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

export function hidePopover(host: Host, element: HTMLElement, options: Options = {}) {
  change(host, asWrapper(element), false, options);
}
export function showPopover(host: Host, element: HTMLElement, options: Options = {}) {
  change(host, asWrapper(element), true, options);
}

// The worker has no host imports. Resume the Rust change with each live
// observation, keeping the actual nodes and exceptions in their own realm.
function change(host: Host, element: HTMLElement, opening: boolean, options: Options) {
  const { window } = host;
  const { throwExceptions = false, focusPreviousElement = false, fireEvents = false } = options;
  const source = opening ? asWrapper(options.source ?? null) : (options.source ?? null);
  if (!opening && !valid(window, element, true, null, throwExceptions)) return;
  const document = element.ownerDocument;
  const { doc } = documentState(document);
  let endpoint = opening ? 0 : elementState(element).id;
  let step = rules.dui_popover_begin(doc, endpoint, fireEvents, focusPreviousElement);
  const fail = (code: number) => {
    if (throwExceptions)
      throw new window.DOMException(popoverErrors[code], popoverExceptions[code]);
  };
  if (step === p.DONE) return fail(p.BUSY);
  let previous: Element | null = null;
  try {
    while (step !== p.DONE && step !== p.QUEUE_OPEN) {
      let answer = 0;
      switch (step) {
        case p.CHECK_OPEN:
        case p.RECHECK_OPEN:
        case p.CONFIRM_OPEN:
        case p.CHECK_CLOSE:
        case p.CONFIRM_CLOSE:
          answer = Number(
            valid(
              window,
              element,
              !opening,
              step === p.CHECK_OPEN ? null : document,
              throwExceptions,
            ),
          );
          break;
        case p.BEFORE_OPEN:
        case p.BEFORE_CLOSE:
          answer = Number(
            element.dispatchEvent(
              new window.ToggleEvent("beforetoggle", {
                cancelable: opening,
                oldState: opening ? "closed" : "open",
                newState: opening ? "open" : "closed",
                source,
              }),
            ),
          );
          break;
        case p.READ_MODE:
        case p.READ_FOCUS_MODE:
        case p.COMPARE_MODE:
          answer = mode(element);
          break;
        case p.FIND_PARENT: {
          const ancestor = topmostPopoverAncestor(element, source);
          endpoint = ancestor ? elementState(ancestor).id : 0;
          answer = endpoint;
          break;
        }
        case p.CLOSE_HINTS:
        case p.CLOSE_AUTOS: {
          const focus = !opening && focusPreviousElement;
          const events = !!rules.dui_popover_events(doc);
          for (const node of sweep(document, endpoint, false))
            hidePopover(host, node, { focusPreviousElement: focus, fireEvents: events });
          for (const node of sweep(document, endpoint, true))
            hidePopover(host, node, { focusPreviousElement: focus });
          break;
        }
        case p.MODE_ERROR:
          return fail(p.CHANGED);
        case p.INSERT: {
          const state = elementState(element);
          state.previous = null;
          previous = document.activeElement;
          add(element, rules.dui_popover_insertion(doc), endpoint);
          visibilityChanged(host, element);
          state.source = source;
          focusPopover(element);
          break;
        }
        case p.REMEMBER:
          elementState(element).previous = previous;
          break;
        case p.REMOVE_NOW:
        case p.REMOVE_LATER:
          remove(document, element, step === p.REMOVE_LATER);
          elementState(element).source = null;
          visibilityChanged(host, element);
          break;
        case p.QUEUE_CLOSE:
          queueToggle(host, element, false, source);
          break;
        case p.READ_PREVIOUS: {
          const state = elementState(element);
          previous = state.previous;
          state.previous = null;
          answer = Number(!!previous);
          break;
        }
        case p.RESTORE:
          answer = Number(
            isShadowIncludingInclusiveDescendant(document.activeElement ?? document, element),
          );
          break;
        case p.FOCUS_PREVIOUS:
          (previous as HTMLElement | null)?.focus?.();
          break;
      }
      step = rules.dui_popover_advance(doc, answer);
    }
  } finally {
    rules.dui_popover_finish(doc);
  }
  if (step === p.QUEUE_OPEN) queueToggle(host, element, true, source);
}
