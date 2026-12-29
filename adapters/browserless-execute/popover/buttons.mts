import formControlHelpers from "jsdom/lib/jsdom/living/helpers/form-controls.js";
import { rules, putUnits, popover as p } from "../worker-rules.mts";
import { isHtmlElement } from "./state.mts";

export function isDisabledElement(element: HTMLElement): boolean {
  return formControlHelpers.isDisabled(element);
}
export function buttonKind(element: HTMLElement) {
  if (!isHtmlElement(element)) return p.NONE;
  const input = element.localName === "input";
  if (!input && element.localName !== "button") return p.NONE;
  const value = input ? (element as HTMLInputElement).type : (element.getAttribute("type") ?? "");
  const command = element.hasAttribute("command") || element.hasAttribute("commandfor");
  const inside = element.parentElement?.localName === "select";
  putUnits(value);
  return rules.dui_popover_button(input, command, inside);
}
