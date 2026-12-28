// Object references and exact JS string identity stay with the live DOM.
// The same Rust rules handle the initial document and each later snapshot.
import { executableClassicScript } from "../scripts/module-types.mts";
import { assetPrefix, html, state } from "../host/artifacts.mjs";
import { sha256Hex } from "../host/digest.mjs";
import { content, isElement, nodeValue } from "../host/node-type.mts";
import { documentScriptsMode, entryOverride } from "../host/options.mjs";
import { mountedFlags } from "../host/reflection.mts";
import { window } from "../host/sandbox.mjs";
import { dom, rules } from "../worker-rules.mts";

const { document } = window;
const traversal = window.NodeFilter.SHOW_ELEMENT | window.NodeFilter.SHOW_TEXT;
export const mappedDocument = state._duiMappedDocument;
export const sitePrefix = mappedDocument?.route ? assetPrefix : undefined;
const binding = rules.dui_dom_binding(
  mappedDocument?.path === window.location.pathname,
  mappedDocument != null && mappedDocument.sha256 === sha256Hex(html),
  Boolean(sitePrefix),
  documentScriptsMode,
  Boolean(state.archivedRoute),
  Boolean(entryOverride),
  Boolean(document.querySelector('script[type="module" i]')),
);
export const mappedPath = Boolean(binding & dom.MAPPED);
export const archivedClassicBoot = Boolean(binding & dom.ARCHIVED_CLASSIC);
export const initialChildren = new WeakMap<Element, Node[]>();
export const initialContent = new WeakSet<Node>();
export const containers = new WeakMap<Element, number>();

function scriptFlags(script: Element) {
  const external = Boolean((script as HTMLScriptElement).src);
  return rules.dui_dom_script(
    external,
    !external && executableClassicScript(script),
    Boolean(script.textContent.trim()),
  );
}
export function indexInitialChildren() {
  for (const element of document.querySelectorAll("*")) {
    const nodes = [...element.childNodes].filter((node) => content(node) & dom.MARKUP);
    initialChildren.set(element, nodes);
    for (const child of nodes) initialContent.add(child);
    const children = element.children;
    let scripts = 0;
    if (archivedClassicBoot) {
      for (const child of children) {
        if (
          child.localName === "script" &&
          scriptFlags(child) === (dom.INLINE_CLASSIC | dom.INLINE_DATA)
        )
          scripts++;
      }
    }
    containers.set(
      element,
      rules.dui_dom_container(archivedClassicBoot, children.length, nodes.length, scripts),
    );
  }
}

export function bodyElements() {
  return document.body?.querySelectorAll("*") ?? [];
}
const body = bodyElements();
export const initialBodyElements = body.length;
export const initialMeaningfulBodyElements = Array.from(body).filter(
  (el) => content(el) & dom.MARKUP,
).length;
export const initialShell = new Set<Node>();
for (const node of document.body?.childNodes ?? []) {
  const role = content(node);
  if (role & dom.SHELL_CHILD) initialShell.add(node);
  if (role & dom.DESCEND) {
    for (const child of node.childNodes) {
      if (content(child) & dom.MARKUP) initialShell.add(child);
    }
  }
}
const scripts = [...document.querySelectorAll("script")].map(scriptFlags);
export const shellInlineScriptData = scripts.filter((flags) => flags & dom.INLINE_DATA).length;
export const shellExecutableInlineScripts = scripts.filter(
  (flags) => flags & dom.INLINE_CLASSIC,
).length;
export const shellModuleScripts = document.querySelectorAll('script[type="module"][src]').length;

export function mainContent() {
  const mains = document.querySelectorAll("main");
  const main = mains[0];
  if (!main) return null;
  const headings = [...main.querySelectorAll("h1")];
  let primary = 0;
  const records = headings.map((node, i) => {
    const title = node.textContent;
    const article = node.closest("article");
    primary = rules.dui_dom_heading(
      primary,
      headings.length,
      i + 1,
      main.contains(article),
      Boolean(node.closest('[hidden],[aria-hidden="true" i],[inert]')),
      Boolean(title.trim()),
    );
    return { node, title, article };
  });
  const text = main.textContent.trim();
  const title = records[primary - 1]?.title ?? "";
  if (!rules.dui_dom_main(mains.length, primary, text === title.trim())) return null;
  return { main, records, primary, text, title };
}
export const original = mappedPath ? mainContent() : null;
export function headingsMatch(current: ReturnType<typeof mainContent>) {
  if (!original || !current) return false;
  return (
    original.primary === current.primary &&
    original.records.length === current.records.length &&
    original.records.every(({ node, title, article }, index) => {
      const now = current.records[index];
      return rules.dui_dom_heading_matches(
        index + 1 === original.primary,
        node === now.node,
        article === now.article,
        title === now.title,
      );
    })
  );
}

// Zero is reserved for a wrapper or sibling that was added after parsing.
export const mountedBody = binding & dom.CAPTURE_BODY ? document.body : null;
function* walk(body: Element) {
  const walker = document.createTreeWalker(body, traversal);
  for (let node: Node | null = body; node; node = walker.nextNode()) yield node;
}
type Initial = { position: number; text: string | null; flags: number };
const initial = new WeakMap<Node, Initial>();
let count = 0;
const flagsOf = (node: Node) => (isElement(node) ? mountedFlags(node) : 0);
if (mountedBody) {
  for (const node of walk(mountedBody)) {
    initial.set(node, { position: ++count, text: nodeValue(node), flags: flagsOf(node) });
  }
}

export function retainedBody() {
  if (!mountedBody) return false;
  let visited = 0;
  for (const node of walk(mountedBody)) {
    const before = initial.get(node);
    visited = rules.dui_dom_visit(
      visited,
      before?.position ?? 0,
      before?.text === nodeValue(node),
      before?.flags ?? 0,
      flagsOf(node),
    );
    if (visited < 0) break;
  }
  return Boolean(rules.dui_dom_retained(document.body === mountedBody, count, visited));
}
