// DOM properties and fresh parses belong to this realm. Rust chooses the
// fields and provenance. Values remain local, including password strings.
import { JSDOM } from "jsdom";
import { window } from "../host/sandbox.mjs";
import { dom, putUnits, rules } from "../worker-rules.mts";

const twins = new WeakMap<Element, { markup: string; element: Element | null }>();

function twin<T extends Element>(node: T): T | null {
  try {
    const markup = node.outerHTML;
    const known = twins.get(node);
    if (known?.markup === markup) return known.element as T | null;
    const element = JSDOM.fragment(markup).firstElementChild;
    twins.set(node, { markup, element });
    return element as T | null;
  } catch {
    twins.delete(node);
    return null;
  }
}

function field(kind: number, value: string | number | boolean, parsed?: typeof value) {
  const markup = rules.dui_form_markup(
    kind,
    parsed !== undefined,
    parsed === value,
    value === true,
  );
  return { value, source: markup ? "markup" : "property" };
}

export function formControlState(node: Element) {
  if (node instanceof window.HTMLInputElement) {
    putUnits(node.type);
    const fields = rules.dui_form_fields(dom.FORM_INPUT);
    if (fields & dom.FORM_VALUE)
      return { value: field(dom.FORM_VALUE, node.value, twin(node)?.value) };
    if (fields & dom.FORM_CHECKED) {
      return {
        checked: field(dom.FORM_CHECKED, node.checked, twin(node)?.checked),
        indeterminate:
          fields & dom.FORM_MIXED ? field(dom.FORM_MIXED, node.indeterminate) : undefined,
      };
    }
    if (fields === dom.FORM_EMPTY) return {};
  }
  if (node instanceof window.HTMLTextAreaElement)
    return {
      value: field(rules.dui_form_fields(dom.FORM_TEXTAREA), node.value, twin(node)?.value),
    };
  if (node instanceof window.HTMLSelectElement)
    return {
      selectedIndex: field(
        rules.dui_form_fields(dom.FORM_SELECT),
        node.selectedIndex,
        twin(node)?.selectedIndex,
      ),
    };
  if (node instanceof window.HTMLOptionElement) {
    const parent = node.parentElement;
    const outer = parent?.parentElement;
    const depth = rules.dui_form_owner(
      parent instanceof window.HTMLSelectElement,
      parent instanceof window.HTMLOptGroupElement,
      outer instanceof window.HTMLSelectElement,
    );
    const owner = [null, parent, outer][depth] as HTMLSelectElement | null;
    if (!owner) return;
    // Both tree walks visit the select first. Its parse belongs to this
    // observation. Serializing the whole select per option would be quadratic.
    const parsed = twins.get(owner)?.element as HTMLSelectElement | null | undefined;
    return {
      selected: field(
        rules.dui_form_fields(dom.FORM_OPTION),
        node.selected,
        parsed?.options?.[node.index]?.selected,
      ),
    };
  }
}
