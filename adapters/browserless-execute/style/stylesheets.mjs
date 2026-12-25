// The style sheets of the document as evidence: text, media, source and refusals.
import { remoteStylesheetDecision } from '../remote-rules.mjs';
import { xpath } from '../dom/xpath.mjs';
import { html, readArtifact } from '../host/artifacts.mjs';
import { baseUrl } from '../host/options.mjs';
import { window } from '../host/sandbox.mjs';
import {
  remoteResourceEntry, resolveLocal, resourceEntry, stylesheetResponseDecision,
} from '../network/served-resources.mjs';
import { cssomModifiedSheets } from './cssom-writes.mjs';

const initialStylesheetOwners = new WeakMap(
  [...window.document.querySelectorAll('style, link')].filter(stylesheetOwner)
    .map((node) => [node, Boolean(node.sheet?.disabled ?? node.disabled)]),
);

export function stylesheetOwner(node) {
  if (!node || node.nodeType !== 1) return false;
  if (node.closest?.('noscript')) return false;
  if (node.localName === 'style') return true;
  if (node.localName !== 'link') return false;
  return (node.getAttribute('rel') ?? '').split(/\s+/).some((part) => part.toLowerCase() === 'stylesheet');
}

// Initial inline-sheet evidence is captured before application code runs. CSSOM
// serialization is compared with the settled serialization so runtime mutations are
// evidence rather than guesses. The raw source range is best-effort provenance used
// only to replace the corresponding map-time rules when the sheet changed.
const initialStyleEvidence = new WeakMap();
export function captureInitialStyles() {
  let initialStyleSearchIndex = 0;
  for (const node of window.document.querySelectorAll('style')) {
    if (!stylesheetOwner(node)) continue;
    const textContent = node.textContent ?? '';
    let sourceStartByte;
    let sourceEndByte;
    if (textContent) {
      const start = html.indexOf(textContent, initialStyleSearchIndex);
      if (start >= 0) {
        const end = start + textContent.length;
        initialStyleSearchIndex = end;
        sourceStartByte = Buffer.byteLength(html.slice(0, start), 'utf8');
        sourceEndByte = Buffer.byteLength(html.slice(0, end), 'utf8');
      }
    }
    const initialSheet = node.sheet ?? null;
    const evidence = styleElementEvidence(node, initialSheet);
    initialStyleEvidence.set(node, {
      cssText: evidence.status === 'readable' ? evidence.cssText : undefined,
      textContent,
      baseURI: node.baseURI,
      sourceStartByte,
      sourceEndByte,
    });
  }
}

export function stylesheetMedia(sheet, owner) {
  const value = sheet?.media?.mediaText ?? owner?.getAttribute('media') ?? '';
  return String(value ?? '');
}

export function cssomStylesheetText(sheet) {
  if (!sheet) return { status: 'unreadable', reason: 'jsdom did not expose a CSSStyleSheet object' };
  let rules;
  try {
    rules = sheet.cssRules;
  } catch (error) {
    return { status: 'unreadable', reason: `cssRules is unavailable: ${error instanceof Error ? error.message : String(error)}` };
  }
  if (!rules) return { status: 'unreadable', reason: 'cssRules is null' };
  try {
    const parts = [...rules].map((rule) => rule.cssText);
    // `@import` rules stay in the serialized text; expansion resolves them against the
    // remote stylesheet input or keeps the sheet unknown.
    return { status: 'readable', cssText: parts.join('\n'), ruleCount: parts.length };
  } catch (error) {
    return { status: 'unreadable', reason: `cssRules could not be serialized: ${error instanceof Error ? error.message : String(error)}` };
  }
}

// CSSOM serialization is lossy: jsdom merges some longhand pairs into names that are not
// CSS properties. A style element's own text is the lossless source of its rules unless
// the sheet was changed through CSSOM (cssomModifiedSheets). SVG style elements are
// stylesheets even where jsdom exposes no CSSStyleSheet object for them.
function styleElementText(node) {
  let text;
  try {
    text = node.textContent;
  } catch (error) {
    return { status: 'unreadable', reason: `style element text could not be observed: ${error instanceof Error ? error.message : String(error)}` };
  }
  if (typeof text !== 'string') return { status: 'unreadable', reason: 'style element textContent is not observable text' };
  return { status: 'readable', cssText: text };
}

export function styleElementEvidence(node, sheet) {
  const evidence = cssomStylesheetText(sheet);
  const text = styleElementText(node);
  if (text.status !== 'readable') return text;
  if (!sheet || !cssomModifiedSheets.has(sheet)) {
    return {
      status: 'readable',
      cssText: text.cssText,
      ruleCount: evidence.ruleCount,
      unsupportedReason: evidence.unsupportedReason,
      source: 'element-text',
    };
  }
  if (evidence.status === 'readable') return evidence;
  return {
    ...evidence,
    reason: `${evidence.reason}; the sheet was modified through CSSOM, so the element text is not evidence of its current rules`,
  };
}

function declaredStylesheetText(href) {
  if (!href) return null;
  for (const candidate of [href, new URL(href, baseUrl).href]) {
    const entry = resourceEntry(candidate);
    if (entry && typeof entry === 'object' && typeof entry.body === 'string') return entry.body;
  }
  return null;
}

export function linkedStylesheetEvidence(node, sheet) {
  if (cssomModifiedSheets.has(sheet)) return cssomStylesheetText(sheet);
  const href = node.getAttribute('href') ?? '';
  const file = href ? resolveLocal(href, false, 'style') : null;
  if (file) {
    const decision = stylesheetResponseDecision(file, new URL(href, baseUrl).href, node.ownerDocument);
    if (decision.outcome === 'refused') {
      return { status: 'failed', source: 'local-file', file, contentType: decision.contentType, reason: decision.reason };
    }
    if (decision.outcome === 'unknown') {
      return { status: 'unreadable', source: 'local-file', file, contentType: decision.contentType, reason: decision.reason };
    }
    try {
      return {
        status: 'readable', source: 'local-file', file, contentType: decision.contentType,
        cssText: readArtifact(file, 'utf8'),
      };
    } catch (error) {
      return { status: 'unreadable', source: 'local-file', file, reason: `local stylesheet could not be read: ${error instanceof Error ? error.message : String(error)}` };
    }
  }
  const declared = declaredStylesheetText(href);
  if (declared !== null) return { status: 'readable', source: 'declared-resource', cssText: declared };
  const exact = resourceEntry(href) ?? resourceEntry(new URL(href, baseUrl).href);
  if (exact === 'failed') return { status: 'failed', source: 'declared-resource', reason: 'declared stylesheet resource failed' };
  const remote = href ? remoteResourceEntry(href) : undefined;
  if (remote) {
    const absolute = new URL(href, baseUrl).href;
    const decision = remoteStylesheetDecision(remote, absolute);
    if (decision.outcome === 'accepted') {
      return {
        status: 'readable', source: 'remote-resource', contentType: decision.contentType,
        finalUrl: remote.finalUrl, sha256: remote.sha256, cssText: remote.body,
      };
    }
    if (decision.outcome === 'refused') {
      return { status: 'failed', source: 'remote-resource', contentType: decision.contentType, reason: decision.reason };
    }
    return {
      status: 'unreadable', source: 'remote-resource',
      ...(decision.contentType !== undefined ? { contentType: decision.contentType } : {}),
      reason: decision.reason,
    };
  }
  let remoteHref = false;
  try {
    const url = new URL(href, baseUrl);
    remoteHref = (url.protocol === 'http:' || url.protocol === 'https:') && url.origin !== new URL(baseUrl).origin;
  } catch { /* an invalid href is reported below */ }
  if (remoteHref) {
    return {
      status: 'unreadable', source: sheet ? 'cssom' : 'unavailable-resource',
      reason: 'remote stylesheet link was not read: dui reads the remote stylesheets that the initial document links or imports',
    };
  }
  return {
    status: 'unreadable', source: sheet ? 'cssom' : 'unavailable-resource',
    reason: 'stylesheet link does not resolve to a readable local artifact or declared resource',
  };
}

export function collectStylesheets() {
  const out = [];
  const owners = [...window.document.querySelectorAll('style, link')].filter((node) => stylesheetOwner(node));
  owners.forEach((node, index) => {
    const kind = node.localName;
    const sheet = node.sheet ?? [...window.document.styleSheets].find((candidate) => candidate.ownerNode === node) ?? null;
    const evidence = kind === 'link' ? linkedStylesheetEvidence(node, sheet) : styleElementEvidence(node, sheet);
    const initialEvidence = initialStyleEvidence.get(node);
    const initial = initialStylesheetOwners.has(node);
    const disabled = Boolean(sheet?.disabled ?? node.disabled);
    const runtimeModified = Boolean(initial && (
      cssomModifiedSheets.has(sheet)
      || initialStylesheetOwners.get(node) !== disabled
      || (kind === 'style' && initialEvidence && initialEvidence.cssText !== evidence.cssText)
    ));
    out.push({
      order: index,
      kind,
      href: kind === 'link' ? (node.getAttribute('href') ?? '') : undefined,
      resolvedHref: kind === 'link' && node.getAttribute('href') ? new URL(node.getAttribute('href'), baseUrl).href : undefined,
      ownerXpath: xpath(node),
      media: stylesheetMedia(sheet, node),
      disabled,
      initial,
      runtimeModified,
      initialCssText: initialEvidence?.cssText,
      initialText: initialEvidence?.textContent,
      ...(initialEvidence?.baseURI === node.baseURI && node.baseURI === baseUrl
        ? { usesDocumentUrl: true } : {}),
      sourceStartByte: initialEvidence?.sourceStartByte,
      sourceEndByte: initialEvidence?.sourceEndByte,
      ...evidence,
    });
  });
  let adopted = [];
  try {
    adopted = Array.from(window.document.adoptedStyleSheets ?? []);
  } catch (error) {
    out.push({
      order: owners.length,
      kind: 'adopted',
      status: 'unreadable',
      reason: `adoptedStyleSheets is unreadable: ${error instanceof Error ? error.message : String(error)}`,
    });
    return out;
  }
  adopted.forEach((sheet, index) => {
    const evidence = cssomStylesheetText(sheet);
    out.push({
      order: owners.length + index,
      kind: 'adopted',
      media: stylesheetMedia(sheet, null),
      disabled: Boolean(sheet?.disabled),
      initial: false,
      ...evidence,
    });
  });
  return out;
}
