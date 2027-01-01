// The style sheets of the document as evidence: text, media, source and refusals.
import { xpath } from '../host/paths.mts';
import { html } from '../host/artifacts.mjs';
import { isElement } from '../host/node-type.mts';
import { baseUrl } from '../host/options.mts';
import { dom, window } from '../host/sandbox.mjs';
import { initialSheetOwners, styleSourceRanges } from './style-blocks.mts';
import { linkedSheetText, sheetHasChanged } from '../host/page-objects.mts';
import { documentBaseUrl } from '../network/served-resources.mts';
import { cssomModifiedSheets, ruleText } from './cssom-writes.mjs';

const initialStylesheetOwners = initialSheetOwners(
  [...window.document.querySelectorAll('style, link')].filter(stylesheetOwner),
);

export function stylesheetOwner(node) {
  if (!isElement(node)) return false;
  if (node.closest?.('noscript')) return false;
  if (node.localName === 'style') return true;
  if (node.localName !== 'link') return false;
  return (node.getAttribute('rel') ?? '').split(/\s+/).some((part) => part.toLowerCase() === 'stylesheet');
}

// Initial inline-sheet evidence is captured before application code runs. CSSOM
// serialization is compared with the settled serialization. The parser ties
// each initial owner to its original byte range independently of its text.
const initialStyleEvidence = new WeakMap();
export function captureInitialStyles() {
  const sourceRange = styleSourceRanges(dom, html);
  for (const node of window.document.querySelectorAll('style')) {
    if (!stylesheetOwner(node)) continue;
    const textContent = node.textContent ?? '';
    const initialSheet = node.sheet ?? null;
    const evidence = styleElementEvidence(node, initialSheet);
    initialStyleEvidence.set(node, {
      cssText: evidence.status === 'readable' ? evidence.cssText : undefined,
      textContent,
      baseURI: node.baseURI,
      ...sourceRange(node),
    });
  }
}

export function stylesheetMedia(sheet, owner) {
  const value = sheet?.media?.mediaText ?? owner?.getAttribute('media') ?? '';
  return String(value ?? '');
}

export function cssomStylesheetText(sheet) {
  let rules;
  try {
    rules = sheet.cssRules;
  } catch (error) {
    // CSSOM refuses the rules of a sheet of another origin. The present document marks no sheet so.
    return { status: 'unreadable', reason: `cssRules is unavailable: ${error instanceof Error ? error.message : String(error)}` };
  }
  try {
    // `@import` rules stay in the serialized text; expansion resolves them against the
    // remote stylesheet input or keeps the sheet unknown.
    return { status: 'readable', cssText: [...rules].map(ruleText).join('\n') };
  } catch (error) {
    return { status: 'unreadable', reason: `cssRules could not be serialized: ${error instanceof Error ? error.message : String(error)}` };
  }
}

// CSSOM serialization is lossy: jsdom merges some longhand pairs into names that are not
// CSS properties. A style element's own text is the lossless source of its rules unless
// the sheet was changed through CSSOM (cssomModifiedSheets). SVG style elements are
// stylesheets even where jsdom exposes no CSSStyleSheet object for them.
export function styleElementEvidence(node, sheet) {
  // Writing out the rules of a sheet takes long, and nobody reads them while it is unchanged.
  if (!sheet || !cssomModifiedSheets.has(sheet)) {
    return { status: 'readable', cssText: node.textContent, source: 'element-text' };
  }
  const evidence = cssomStylesheetText(sheet);
  if (evidence.status === 'readable') return evidence;
  return {
    ...evidence,
    reason: `${evidence.reason}; the sheet was modified through CSSOM, so the element text is not evidence of its current rules`,
  };
}

export function linkedStylesheetEvidence(node, sheet) {
  return cssomModifiedSheets.has(sheet) ? cssomStylesheetText(sheet) : linkedSheetText(node, sheet);
}

export function collectStylesheets() {
  const out = [];
  const owners = [...window.document.querySelectorAll('style, link')].filter((node) => stylesheetOwner(node));
  owners.forEach((node, index) => {
    const kind = node.localName;
    const sheet = node.sheet ?? [...window.document.styleSheets].find((candidate) => candidate.ownerNode === node) ?? null;
    const evidence = kind === 'link' ? linkedStylesheetEvidence(node, sheet) : styleElementEvidence(node, sheet);
    const initialEvidence = initialStyleEvidence.get(node);
    const original = initialStylesheetOwners.get(node);
    const initial = original !== undefined;
    const disabled = Boolean(sheet?.disabled ?? node.disabled);
    const runtimeModified = sheetHasChanged(
      original, cssomModifiedSheets.has(sheet), disabled,
      kind === 'style' ? initialEvidence : undefined, evidence,
    );
    out.push({
      order: index,
      kind,
      href: kind === 'link' ? (node.getAttribute('href') ?? '') : undefined,
      resolvedHref: kind === 'link' && node.getAttribute('href') ? new URL(node.getAttribute('href'), documentBaseUrl()).href : undefined,
      ownerXpath: xpath(node),
      media: stylesheetMedia(sheet, node),
      disabled,
      initial,
      initialHref: original?.initialHref,
      initialBaseURI: original?.initialBaseURI,
      initialOwnerCount: original?.initialOwnerCount,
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
  const adopted = [...(window.document.adoptedStyleSheets ?? [])];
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
