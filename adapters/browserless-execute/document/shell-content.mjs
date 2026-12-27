// The shipped content of the document before any script ran, and whether it survived.
import { executableClassicScript } from '../document-scripts.mjs';
import { assetPrefix, html, state } from '../host/artifacts.mjs';
import { sha256Hex } from '../host/digest.mjs';
import { nodeTypeOf } from '../host/node-type.mts';
import { documentScriptsMode, entryOverride } from '../host/options.mjs';
import { window } from '../host/sandbox.mjs';
import { mountedFlags } from '../host/reflection.mts';

// A literal mapped route is evidence only for the exact bytes selected by the CLI.
export const mappedDocument = state._duiMappedDocument;
export const sitePrefix = mappedDocument?.route ? assetPrefix : undefined;
export const mappedPath = mappedDocument?.path === window.location.pathname &&
  mappedDocument.sha256 === sha256Hex(html);
export const NON_MARKUP_BODY_TAGS = new Set(['script', 'style', 'template', 'link', 'meta', 'noscript']);
export const initialMeaningfulChildren = new WeakMap();
// A classic prelude to a separate module is not the app entry.
export const archivedClassicBoot = Boolean(state.archivedRoute) && !entryOverride &&
  !documentScriptsMode && !window.document.querySelector('script[type="module" i]');
export const scriptOnlyContainers = new WeakSet();
export const initialMeaningfulChildSet = new WeakSet();
export const initialContentEmpty = new WeakMap();
export function indexInitialChildren() {
  for (const element of window.document.querySelectorAll('*')) {
    initialContentEmpty.set(element, element.children.length === 0 && (element.textContent ?? '').trim() === '');
    const children = [...element.childNodes].filter((child) => {
      const type = nodeTypeOf(child);
      return (type === 1 && !NON_MARKUP_BODY_TAGS.has(child.localName))
        || (type === 3 && (child.textContent ?? '').trim() !== '');
    });
    initialMeaningfulChildren.set(element, children);
    if (archivedClassicBoot && !children.length && element.children.length &&
        [...element.children].every(child => child.localName === 'script' &&
          executableDataScript(child) && inlineScriptData(child))) {
      scriptOnlyContainers.add(element);
    }
    for (const child of children) initialMeaningfulChildSet.add(child);
  }
}

export const removedInitialMeaningfulChildren = new WeakSet();
export function bodyElementCount() {
  return window.document.body?.querySelectorAll('*').length ?? 0;
}
function meaningfulBodyElementCount() {
  if (!window.document.body) return 0;
  return [...window.document.body.querySelectorAll('*')].filter(
    (element) => !NON_MARKUP_BODY_TAGS.has(element.localName),
  ).length;
}
function collectInitialShellMarkupNodes() {
  if (!window.document.body) return [];
  const nodes = [];
  for (const child of window.document.body.childNodes) {
    const type = nodeTypeOf(child);
    if (type === 3) {
      if ((child.textContent ?? '').trim() !== '') nodes.push(child);
      continue;
    }
    if (type !== 1 || NON_MARKUP_BODY_TAGS.has(child.localName)) continue;
    for (const contentNode of child.childNodes) {
      const contentType = nodeTypeOf(contentNode);
      if (contentType === 1 && !NON_MARKUP_BODY_TAGS.has(contentNode.localName)) {
        nodes.push(contentNode);
      } else if (contentType === 3 && (contentNode.textContent ?? '').trim() !== '') {
        nodes.push(contentNode);
      }
    }
  }
  return nodes;
}
function executableDataScript(script) {
  return !script.src && executableClassicScript(script);
}
function inlineScriptData(script) {
  return !script.src && (script.textContent ?? '').trim() !== '';
}
// The original main content must survive in place. A replaced shell, a
// heading-only stub, or a change of body text cannot resolve router ambiguity.
export function documentContent() {
  const mains = window.document.querySelectorAll('main');
  if (mains.length !== 1) return null;
  const main = mains[0];
  const headings = main.querySelectorAll('h1');
  if (!headings.length) return null;
  // A card may have its own heading. Bind every such heading to its
  // original article instead of picking the first heading in the tree.
  const articles = [];
  let heading = null;
  let headingIndex = 0;
  for (const node of headings) {
    const title = node.textContent;
    if (!title.trim() || node.closest('[hidden],[aria-hidden="true" i],[inert]')) return null;
    const article = node.closest('article');
    if (headings.length > 1 && article && main.contains(article)) {
      articles.push({ node, article, title });
    } else {
      if (heading) return null;
      headingIndex = articles.length;
      heading = node;
    }
  }
  if (!heading) return null;
  const text = main.textContent.trim();
  if (text === heading.textContent.trim()) return null;
  return { main, heading, headingIndex, text, title: heading.textContent, articles };
}
export function retainsHeadings(original, current) {
  return Boolean(current && original.heading === current.heading &&
    original.headingIndex === current.headingIndex && original.articles.length === current.articles.length &&
    original.articles.every(({ node, article, title }, i) => {
      const actual = current.articles[i];
      return actual.node === node && actual.article === article && actual.title === title;
    }));
}
export const originalContent = mappedPath ? documentContent() : null;
// Static pages can have several headings or none. Pin the shipped body
// itself and its contents, independently of the module hydration proof.
export const mountedBody = mappedPath && sitePrefix && documentScriptsMode ? window.document.body : null;
// Compare original object identities, document order, text and visibility
// flags on those original nodes. Generated additive nodes are ignored here
// and proved separately; a wrapper may therefore enclose shipped markup
// without changing its order.
// Attribute changes remain subject to the host's static mutation and style checks.
function mountedBodyNodes(body) {
  const walker = window.document.createTreeWalker(body, 5 /* elements and text */);
  const nodes = [];
  for (let node = body; node; node = walker.nextNode()) {
    nodes.push({ node, text: node.nodeValue, flags: nodeTypeOf(node) === 1 ? mountedFlags(node) : 0 });
  }
  return nodes;
}
const mountedNodes = mountedBody ? mountedBodyNodes(mountedBody) : null;
export function retainsMountedBody() {
  if (!mountedBody || mountedBody !== window.document.body || mountedNodes.length < 2) return false;
  const original = new Set(mountedNodes.map(({ node }) => node));
  let index = 0;
  for (const { node, text, flags } of mountedBodyNodes(mountedBody)) {
    if (!original.has(node)) continue;
    const initial = mountedNodes[index++];
    if (!initial || node !== initial.node || text !== initial.text || flags !== initial.flags) return false;
  }
  return index === mountedNodes.length;
}
export const initialBodyElements = bodyElementCount();
export const initialMeaningfulBodyElements = meaningfulBodyElementCount();
export const initialShellMarkupNodes = collectInitialShellMarkupNodes();
export const initialShellMarkupNodeSet = new Set(initialShellMarkupNodes);
export const removedInitialShellMarkupNodes = new Set();
export const shellHasInitialMarkup = initialShellMarkupNodes.length > 0;
export const shellExecutableInlineScripts = [...window.document.querySelectorAll('script')].filter(executableDataScript).length;
export const shellInlineScriptData = [...window.document.querySelectorAll('script')].filter(inlineScriptData).length;
export const shellModuleScripts = window.document.querySelectorAll('script[type="module"][src]').length;
