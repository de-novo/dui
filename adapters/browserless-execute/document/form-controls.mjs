// Live form control state and whether the markup alone explains it.
import { JSDOM } from 'jsdom';
import { window } from '../host/sandbox.mjs';

// Form controls keep their live state in IDL properties that are not reflected to content
// attributes (HTML: the value, checkedness and selectedness of input, textarea, select and
// option). The settled tree records that state as observed facts. Each field also says
// where it comes from: `markup` when the element's own serialized markup, parsed fresh,
// yields the same state, and `property` when only the live IDL property shows it.
const markupTwins = new WeakMap();
function markupTwin(element) {
  if (markupTwins.has(element)) return markupTwins.get(element);
  let twin = null;
  try {
    twin = JSDOM.fragment(element.outerHTML).firstElementChild ?? null;
  } catch {
    twin = null;
  }
  markupTwins.set(element, twin);
  return twin;
}
function controlField(value, markupValue) {
  return { value, source: markupValue === value ? 'markup' : 'property' };
}
function ownerSelect(option) {
  const parent = option.parentElement;
  if (parent instanceof window.HTMLSelectElement) return parent;
  if (parent instanceof window.HTMLOptGroupElement && parent.parentElement instanceof window.HTMLSelectElement) {
    return parent.parentElement;
  }
  return null;
}
export function formControlState(node) {
  if (node instanceof window.HTMLInputElement) {
    const twin = markupTwin(node);
    const type = node.type;
    const control = {};
    if (type === 'checkbox' || type === 'radio') {
      control.checked = controlField(node.checked, twin?.checked);
      if (type === 'checkbox') control.indeterminate = controlField(node.indeterminate, false);
    } else if (type !== 'file') {
      control.value = controlField(node.value, twin?.value);
    }
    return control;
  }
  if (node instanceof window.HTMLTextAreaElement) {
    return { value: controlField(node.value, markupTwin(node)?.value) };
  }
  if (node instanceof window.HTMLSelectElement) {
    return { selectedIndex: controlField(node.selectedIndex, markupTwin(node)?.selectedIndex) };
  }
  if (node instanceof window.HTMLOptionElement) {
    const select = ownerSelect(node);
    if (!select) return undefined;
    const twinOption = markupTwin(select)?.options?.[node.index];
    return { selected: controlField(node.selected, twinOption?.selected) };
  }
  return undefined;
}
