// Runtime-created nodes whose owner in the shipped document is proven.
import idlUtils from 'jsdom/lib/generated/idl/utils.js';
import { documentScriptsMode } from '../host/options.mjs';
import { window } from '../host/sandbox.mjs';
import { elementProvenance, shippedPaths } from '../provenance/elements.mjs';
import { emptyIconSlot, iconSiblings, iconSlots } from './icon-slots.mjs';
import { directlyCreatedElement, hasShadowTree } from './shipped-elements.mjs';

// A text annotation may extend an existing caption. Preserve references to
// the original children, not markup or an application-supplied identifier.
const annotationHosts = new Set(['label', 'legend', 'caption', 'figcaption', 'dt', 'th', 'p',
  'h1', 'h2', 'h3', 'h4', 'h5', 'h6']);
const annotationTags = new Set(['span', 'small', 'strong', 'em', 'mark', 'sup', 'sub']);
const annotationContent = new WeakMap();
export const initialContentEmpty = new WeakMap();
export function indexInitialContent() {
  for (const element of window.document.querySelectorAll('*')) {
    if (documentScriptsMode && emptyIconSlot(element)) {
      const parent = element.parentElement;
      if (parent instanceof window.HTMLElement && shippedPaths.get(parent)?.startsWith('/html[1]/body[1]/') &&
          parent.childNodes.length <= 256 && !parent.hasAttribute('is') && !hasShadowTree(parent) &&
          idlUtils.implForWrapper(parent)?._isValue == null) {
        let before = iconSiblings.get(parent);
        if (!before) {
          before = [...parent.childNodes].filter(n => n.nodeType !== 8).map(n => [n, n.nodeValue]);
          iconSiblings.set(parent, before);
        }
        iconSlots.set(element, { parent, old: element, before });
      }
    }
    if (documentScriptsMode && annotationHosts.has(element.localName) &&
        [...element.childNodes].some(n => n.nodeType === 3 && n.data.trim())) {
      annotationContent.set(element, [...element.childNodes].map(node => [node, node.nodeValue]));
    }
    initialContentEmpty.set(element, element.children.length === 0 && (element.textContent ?? '').trim() === '');
  }
}

// Preserve ownership of parsed markup without assigning the container's
// source location to its children. The native setter runs exactly once.
// Only an initially empty, still empty shipped container can qualify.
const parsedDocumentNodes = new WeakMap();
function documentContainer(node) {
  const path = shippedPaths.get(node);
  return path?.startsWith('/html[1]/body[1]/') && node.ownerDocument === window.document &&
    node instanceof window.HTMLElement && !hasShadowTree(node) &&
    ['main', 'div', 'span', 'section', 'article', 'aside', 'header', 'footer', 'output'].includes(node.localName) &&
    !node.hasAttribute('is') && idlUtils.implForWrapper(node)?._isValue == null;
}
export function installParsedMarkupOwnership() {
  if (documentScriptsMode) {
    const proto = window.Element.prototype;
    const descriptor = Object.getOwnPropertyDescriptor(proto, 'innerHTML');
    if (descriptor?.configurable && descriptor.set) {
      Object.defineProperty(proto, 'innerHTML', {
        ...descriptor,
        set(value) {
          const eligible = initialContentEmpty.get(this) && documentContainer(this) &&
            this.isConnected && !this.firstChild && typeof value === 'string';
          descriptor.set.call(this, value);
          if (!eligible) return;
          // Record actual references and their direct owners. Never transfer
          // proof to clones, nodes adopted from another tree or later moves.
          const pending = [this];
          while (pending.length) {
            const parent = pending.pop();
            for (const child of parent.children) {
              if (shippedPaths.has(child) || elementProvenance.has(child)) continue;
              parsedDocumentNodes.set(child, { parent, owner: this });
              pending.push(child);
            }
          }
        },
      });
    }
  }
}

function annotationOwner(element) {
  const parent = element.parentElement;
  const original = annotationContent.get(parent);
  if (!original || !annotationTags.has(element.localName) || !element.isConnected ||
      !(element instanceof window.HTMLElement) || !directlyCreatedElement(element) ||
      !(parent instanceof window.HTMLElement) || parent.hasAttribute('is') ||
      idlUtils.implForWrapper(parent)?._isValue != null || hasShadowTree(parent) ||
      element.childNodes.length !== 1 || element.firstChild.nodeType !== 3 ||
      !element.firstChild.data.trim() || parent.lastChild !== element ||
      parent.childNodes.length !== original.length + 1) return undefined;
  // Only the trailing element can be a candidate, so this prefix check is
  // linear across all owners, even under a very large sibling list.
  let current = parent.firstChild;
  for (const [node, value] of original) {
    if (current !== node || node.nodeValue !== value) return undefined;
    current = current.nextSibling;
  }
  const owner = shippedPaths.get(parent);
  return current === element && owner?.startsWith('/html[1]/body[1]/') ? owner : undefined;
}
const runtimeAdditiveTags = new Set([
  'a', 'abbr', 'article', 'aside', 'b', 'bdi', 'bdo', 'blockquote', 'br', 'button',
  'cite', 'code', 'data', 'dd', 'del', 'dfn', 'div', 'dl', 'dt', 'em', 'figcaption',
  'figure', 'footer', 'h1', 'h2', 'h3', 'h4', 'h5', 'h6', 'header', 'hr', 'i', 'ins',
  'kbd', 'li', 'main', 'mark', 'nav', 'ol', 'output', 'p', 'pre', 'q', 'rp', 'rt',
  'ruby', 's', 'samp', 'section', 'small', 'span', 'strong', 'sub', 'sup', 'time',
  'u', 'ul', 'var', 'wbr',
]);
function nearestRuntimeOwner(element) {
  let current = element.parentElement;
  while (current) {
    const owner = shippedPaths.get(current);
    if (owner) return owner;
    current = current.parentElement;
  }
  return undefined;
}
function runtimeBodyOwner(owner) {
  return owner === '/html[1]/body[1]' || owner?.startsWith('/html[1]/body[1]/');
}
function runtimeAdditiveAttributes(element) {
  for (const attribute of element.attributes) {
    const name = attribute.name;
    if (name === 'class' || name === 'id' || name === 'style' || name.startsWith('aria-') ||
        (name === 'href' && element.localName === 'a') ||
        (name === 'type' && element.localName === 'button' && attribute.value.toLowerCase() === 'button')) continue;
    return false;
  }
  return true;
}
function sameDocumentFragmentAnchor(element) {
  const fragment = element.getAttribute('href');
  if (!fragment?.startsWith('#') || fragment.length === 1) return false;
  try {
    return new URL(fragment, element.baseURI).href.split('#')[0] === window.location.href.split('#')[0];
  } catch { return false; }
}
function runtimeInteractiveTag(element) {
  return element.localName === 'a' || element.localName === 'button';
}
function generatedInteractiveAncestor(element) {
  let current = element.parentElement;
  while (current && !shippedPaths.has(current)) {
    if (runtimeInteractiveTag(current)) return true;
    current = current.parentElement;
  }
  return false;
}
function directText(element) {
  return [...element.childNodes].some((node) => node.nodeType === 3 && node.data.trim());
}
function runtimeAdditiveElement(element) {
  if (!directlyCreatedElement(element) || !(element instanceof window.HTMLElement) ||
      !runtimeAdditiveTags.has(element.localName) || !runtimeAdditiveAttributes(element)) return false;
  if (element.localName === 'a' && !sameDocumentFragmentAnchor(element)) return false;
  if (directText(element) && !runtimeInteractiveTag(element) && !generatedInteractiveAncestor(element)) return false;
  if (!runtimeInteractiveTag(element)) return true;
  for (const descendant of element.querySelectorAll('*')) {
    if (shippedPaths.has(descendant)) return false;
  }
  for (let current = element.parentElement; current; current = current.parentElement) {
    if (['a', 'button', 'label'].includes(current.localName)) return false;
  }
  return true;
}
export function runtimeDocumentOwner(element) {
  if (shippedPaths.has(element)) return undefined;
  const annotation = annotationOwner(element);
  if (annotation) return { mechanism: 'createElement', owner: annotation, annotation: true };
  const parsed = parsedDocumentNodes.get(element);
  if (parsed) {
    if (parsed.parent !== element.parentElement || !element.isConnected ||
        element.ownerDocument !== window.document || !(element instanceof window.HTMLElement) ||
        hasShadowTree(element) || idlUtils.implForWrapper(element)?._isValue != null ||
        !documentContainer(parsed.owner)) return undefined;
    return { mechanism: 'innerHTML', owner: shippedPaths.get(parsed.owner) };
  }
  if (!runtimeAdditiveElement(element)) return undefined;
  const owner = nearestRuntimeOwner(element);
  return runtimeBodyOwner(owner) ? { mechanism: 'createElement', owner } : undefined;
}

// A detached, passive layout probe must already be gone when the observer
// sees the insertion. A node surviving even one checkpoint cannot qualify
// later merely by disappearing. Live generated CSS is verified by the host.
// Ownership, not invisibility. Keep the actual box and styles in the tree.
// The host independently checks the selected snapshot and all dependencies.
// A head link whose rel tokens are all resource hints draws nothing and adds no style
// sheet. It only asks the user agent to fetch or connect ahead of use (#1488).
const RESOURCE_HINT_RELS = new Set(['dns-prefetch', 'modulepreload', 'preconnect', 'prefetch', 'preload']);
const RESOURCE_HINT_ATTRIBUTES = new Set(['as', 'crossorigin', 'fetchpriority', 'href', 'rel', 'type']);
function resourceHintLink(element) {
  const names = Array.from(element.attributes, (attribute) => attribute.name);
  if (!names.includes('rel') || !names.includes('href') ||
      names.some((name) => !RESOURCE_HINT_ATTRIBUTES.has(name))) return false;
  const tokens = element.getAttribute('rel').replace(/[A-Z]/g, (letter) => letter.toLowerCase())
    .split(/[\t\n\f\r ]+/).filter(Boolean);
  return tokens.length > 0 && tokens.every((token) => RESOURCE_HINT_RELS.has(token));
}
function createdLeaf(element) {
  return elementProvenance.get(element)?.mechanism === 'createElement' &&
    element.ownerDocument === window.document && !element.childNodes.length &&
    !hasShadowTree(element) && !shippedPaths.has(element);
}
// Counted apart from runtime-only leaves: the element is never rendered, so it
// cannot leave the drawn screen unverified. Its requests stay in the network ledger.
export function runtimeResourceHint(element) {
  return createdLeaf(element) && element instanceof window.HTMLLinkElement &&
    shippedPaths.get(element.parentElement) === '/html[1]/head[1]' && resourceHintLink(element);
}
export function runtimeOnlyLeaf(element) {
  if (!createdLeaf(element)) return false;
  const owner = shippedPaths.get(element.parentElement);
  if (owner === '/html[1]/head[1]' && element instanceof window.HTMLMetaElement) {
    return element.attributes.length === 2 && element.hasAttribute('content') &&
      ['theme-color', 'color-scheme'].includes(element.getAttribute('name'));
  }
  return owner === '/html[1]/body[1]' &&
    (element instanceof window.HTMLDivElement || element instanceof window.HTMLSpanElement) &&
    element.attributes.length === 1 && !!element.getAttribute('style')?.trim();
}
// The worker witnesses identity and effective link destinations. The host
// independently checks the shape and attributes of the whole selected group.
export function runtimeAccessibilityNode(element) {
  if (!element.isConnected || !directlyCreatedElement(element)) return false;
  if (element instanceof window.HTMLAnchorElement) {
    const fragment = element.getAttribute('href');
    if (!fragment?.startsWith('#') || fragment.length === 1 ||
        !element.parentElement || !directlyCreatedElement(element.parentElement) ||
        shippedPaths.get(element.parentElement.parentElement) !== '/html[1]/body[1]') return false;
    try {
      return new URL(fragment, element.baseURI).href.split('#')[0] === window.location.href.split('#')[0];
    } catch { return false; }
  }
  if (shippedPaths.get(element.parentElement) !== '/html[1]/body[1]') return false;
  if (element instanceof window.HTMLDivElement && element.getAttribute('role') === 'status') {
    return !element.firstChild;
  }
  return (element instanceof window.HTMLDivElement || element.localName === 'nav') &&
    element.firstElementChild instanceof window.HTMLAnchorElement;
}
