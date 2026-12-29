import { rules, putUnits, popover as p } from "../worker-rules.mts";
import { isDisabledElement } from "./buttons.mts";
import { isHtmlElement } from "./state.mts";
import { firstDescendantElement } from "./tree.mts";

function candidate(element: Element) {
  if (!isHtmlElement(element)) return false;
  const disabled = isDisabledElement(element);
  const href = element.hasAttribute("href");
  const editable = element.hasAttribute("contenteditable");
  const index = Number.isFinite(Number.parseInt(element.getAttribute("tabindex") ?? "", 10));
  putUnits(element.localName);
  return !!rules.dui_popover_candidate(disabled, href, editable, index);
}
export function focusPopover(element: HTMLElement) {
  const target = rules.dui_popover_focus(
    element.localName === "dialog",
    element.hasAttribute("autofocus"),
  );
  const control =
    target === p.DIALOG
      ? (firstDescendantElement(element, candidate) ?? element)
      : target === p.SELF
        ? element
        : firstDescendantElement(element, (node) => node.hasAttribute("autofocus"));
  (control as HTMLElement | null)?.focus?.();
}
