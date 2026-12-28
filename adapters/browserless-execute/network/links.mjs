// Link relations: the supported tokens, and preload and prefetch links answered from the build.
import { hostObserver } from '../host/observers.mts';
import { statSync } from 'node:fs';
import idlUtils from 'jsdom/lib/generated/idl/utils.js';
import { asciiLowercase, spaceSeparatedTokens } from '../dom/token-lists.mjs';
import { isElement } from '../host/node-type.mts';
import { servedMode } from '../host/options.mjs';
import { window } from '../host/sandbox.mjs';
import { scheduleVirtual } from '../time/virtual-tasks.mjs';
import { network } from './ledger.mjs';
import { crossOriginUrl, resolveLocal } from './served-resources.mjs';

// `relList.supports()` is feature detection, and applications branch on it. jsdom
// supports only `stylesheet` on link and throws for a and area, so code took fallback
// paths the reference engine never takes (a prefetch `fetch` instead of a prefetch link,
// a modulepreload polyfill). The HTML Standard leaves a link's supported tokens to the
// user agent, so these are the reference engine's answers, measured in Chrome 158
// headless (#1488). Other token lists keep jsdom's own validation.
const REFERENCE_REL_TOKENS = new Map([
  ['link', new Set(['alternate', 'apple-touch-icon', 'apple-touch-icon-precomposed', 'canonical',
    'compression-dictionary', 'dns-prefetch', 'icon', 'manifest', 'modulepreload', 'next',
    'preconnect', 'prefetch', 'preload', 'prerender', 'stylesheet'])],
  ['a', new Set(['noopener', 'noreferrer', 'opener'])],
  ['area', new Set(['noopener', 'noreferrer', 'opener'])],
]);
export function installReferenceRelTokens() {
  const tokenListImpl = Object.getPrototypeOf(idlUtils.implForWrapper(window.document.createElement('link').relList));
  const validationSteps = tokenListImpl._validationSteps;
  tokenListImpl._validationSteps = function (token) {
    const owner = this._element;
    const tokens = this._attributeLocalName === 'rel' && owner?._namespaceURI === 'http://www.w3.org/1999/xhtml'
      ? REFERENCE_REL_TOKENS.get(owner._localName) : undefined;
    if (!tokens) return validationSteps.call(this, token);
    return tokens.has(asciiLowercase(token));
  };
}

// Fetch Standard destinations that load a part of the page itself. A link without one of them
// may name data, which a running server could take from a real backend, so it is never asked.
const SERVED_DESTINATIONS = new Set(["script", "style", "image", "font", "worker", "json"]);

// Preload and prefetch links that name a file in the served build load from it. The
// load event is asynchronous, as in a browser, so listeners attached immediately after
// append still observe it. Any other target fires neither event and stays pending in the
// network ledger with its reason: its outcome depends on a server dui does not run.
// Stylesheet links are not handled here: jsdom fetches them through
// `localResourceInterceptor` and fires `load` or `error` from that fetch's outcome.
export function installLinkResources() {
  const resourceObserver = hostObserver(window, (records) => {
    for (const record of records) {
      for (const node of record.addedNodes) {
        if (!isElement(node) || node.localName !== "link") continue;
        const rel = spaceSeparatedTokens(asciiLowercase(node.getAttribute("rel") ?? ""));
        if (rel.includes("stylesheet")) continue;
        const kind = ["modulepreload", "preload", "prefetch"].find((token) => rel.includes(token));
        if (!kind) continue;
        const href = node.getAttribute("href");
        if (!href) continue;
        const destination = kind === "modulepreload" ? "script" : asciiLowercase(node.getAttribute("as") ?? "");
        const file = servedMode && !SERVED_DESTINATIONS.has(destination) ? null : resolveLocal(href, false, destination);
        let isFile = false;
        try { isFile = Boolean(file) && statSync(file).isFile(); } catch { isFile = false; }
        let url = href;
        try { url = new URL(href, window.document.baseURI).href; } catch { url = href; }
        if (isFile) {
          network.answered.push({ url, type: kind, source: "local-file", file });
          scheduleVirtual(() => node.dispatchEvent(new window.Event("load")), 0, [], false);
          continue;
        }
        network.pending.push({
          url,
          type: kind,
          source: "unavailable",
          reason: crossOriginUrl(url)
            ? "no recorded remote response"
            : "no file in the served build answers this path",
        });
      }
    }
  });
  resourceObserver.observe(window.document, { childList: true, subtree: true });
}
