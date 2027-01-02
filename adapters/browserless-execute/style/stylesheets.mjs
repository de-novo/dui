// The style sheets of the document as evidence: text, media, source and refusals.
import { xpath } from '../host/paths.mts';
import { html } from '../host/artifacts.mjs';
import { isElement, localName, observedElements, inNoscript, observedText, observedAttribute, observedBase, observedSheet, observedDisabled, observedAdopted, observedRules, observedMedia, observedSheetDisabled } from '../host/node-type.mts';
import { baseUrl } from '../host/options.mts';
import { dom, window } from '../host/sandbox.mjs';
import { initialSheetOwners, styleSourceRanges } from './style-blocks.mts';
import { linkedSheetText, sheetHasChanged } from '../host/page-objects.mts';
import { documentBaseUrl } from '../network/served-resources.mts';
import { cssomModifiedSheets, ruleText } from './cssom-writes.mjs';

const initialStylesheetOwners = initialSheetOwners(
  [...observedElements(window.document, 'style, link')].filter(stylesheetOwner),
);

export function stylesheetOwner(node) {
  if (!isElement(node)) return false;
  if (inNoscript(node)) return false;
  if (localName(node) === 'style') return true;
  if (localName(node) !== 'link') return false;
  return (observedAttribute(node, 'rel') ?? '').split(/\s+/).some((part) => part.toLowerCase() === 'stylesheet');
}

// Initial inline-sheet evidence is captured before application code runs. CSSOM
// serialization is compared with the settled serialization. The parser ties
// each initial owner to its original byte range independently of its text.
const initialStyleEvidence = new WeakMap();
export function captureInitialStyles() {
  const sourceRange = styleSourceRanges(dom, html);
  for (const node of observedElements(window.document, 'style')) {
    if (!stylesheetOwner(node)) continue;
    const textContent = observedText(node) ?? '';
    const initialSheet = observedSheet(node);
    const evidence = styleElementEvidence(node, initialSheet);
    initialStyleEvidence.set(node, {
      cssText: evidence.status === 'readable' ? evidence.cssText : undefined,
      textContent,
      baseURI: observedBase(node),
      ...sourceRange(node),
    });
  }
}

export function stylesheetMedia(sheet, owner) {
  const value = sheet ? observedMedia(sheet) : (owner && observedAttribute(owner, 'media')) ?? '';
  return String(value ?? '');
}

export function cssomStylesheetText(sheet) {
  let rules;
  try {
    rules = observedRules(sheet);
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
    return { status: 'readable', cssText: observedText(node), source: 'element-text' };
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
  const owners = [...observedElements(window.document, 'style, link')].filter((node) => stylesheetOwner(node));
  owners.forEach((node, index) => {
    const kind = localName(node);
    const sheet = observedSheet(node);
    const href = kind === 'link' ? (observedAttribute(node, 'href') ?? '') : undefined;
    const ownerBase = observedBase(node);
    const evidence = kind === 'link' ? linkedStylesheetEvidence(node, sheet) : styleElementEvidence(node, sheet);
    const initialEvidence = initialStyleEvidence.get(node);
    const original = initialStylesheetOwners.get(node);
    const initial = original !== undefined;
    const disabled = sheet ? observedSheetDisabled(sheet) : observedDisabled(node);
    const runtimeModified = sheetHasChanged(
      original, cssomModifiedSheets.has(sheet), disabled,
      kind === 'style' ? initialEvidence : undefined, evidence,
    );
    out.push({
      order: index,
      kind,
      href,
      resolvedHref: href ? new URL(href, documentBaseUrl()).href : undefined,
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
      ...(initialEvidence?.baseURI === ownerBase && ownerBase === baseUrl
        ? { usesDocumentUrl: true } : {}),
      sourceStartByte: initialEvidence?.sourceStartByte,
      sourceEndByte: initialEvidence?.sourceEndByte,
      ...evidence,
    });
  });
  const adopted = observedAdopted(window.document);
  adopted.forEach((sheet, index) => {
    const evidence = cssomStylesheetText(sheet);
    out.push({
      order: owners.length + index,
      kind: 'adopted',
      media: stylesheetMedia(sheet, null),
      disabled: observedSheetDisabled(sheet),
      initial: false,
      ...evidence,
    });
  });
  return out;
}
