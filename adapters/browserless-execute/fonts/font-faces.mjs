// FontFace and FontFaceSet.
import { define, window } from '../host/sandbox.mjs';
import { captureGeneratedFrame } from '../provenance/elements.mjs';
import { lookupOriginal } from '../provenance/source-maps.mjs';
import { parseFontData } from './font-binary.mjs';
import {
  cssParseFamilyName, cssParseUnicodeRanges, fontSyntaxError, parseFontDescriptorValue,
  parseFontSrcList,
} from './font-descriptors.mjs';
import {
  allFontFaceSets, completeFontEnvironment, completeFontFace, enqueueFontLoadingTask,
  fontEnvironmentReady, fontFaceInternals, fontFaceSetInternals, makeFontFacePromiseParts,
  markFontFaceLoading, recomputeFontFaceMatching, runtimeFontFaces, switchFontSetLoaded,
  switchFontSetLoading,
} from './font-face-state.mjs';
import { chooseFontSource, copyBufferSource } from './font-loading.mjs';
import { findMatchingFontFaces } from './font-matching.mjs';

let fontFaceSequence = 0;

function captureFontFaceProvenance() {
  const generated = captureGeneratedFrame();
  if (!generated) return null;
  const original = lookupOriginal(generated.file, generated.line, generated.column);
  return { generated, ...(original ? { original } : {}) };
}

function fontFaceRecord(face, parts, provenance) {
  return {
    object: face,
    sequence: fontFaceSequence += 1,
    family: '',
    sourceKind: 'css',
    sourceText: null,
    bytes: null,
    sources: null,
    status: 'unloaded',
    promise: parts.promise,
    resolve: parts.resolve,
    reject: parts.reject,
    sets: new Set(),
    everAdded: false,
    loadCalled: false,
    loadEvidence: { state: 'not-called', attempts: [] },
    provenance,
    style: '',
    weight: '',
    width: '',
    unicodeRange: '',
    variant: '',
    featureSettings: '',
    variationSettings: '',
    display: '',
    ascentOverride: '',
    descentOverride: '',
    lineGapOverride: '',
    sizeAdjust: '',
    matchUnicodeRanges: [[0, 0x10ffff]],
  };
}
function readFontFaceDescriptors(internal, values, syntax) {
  const widthInput = values.stretch !== undefined ? values.stretch : values.width;
  const initial = {
    style: values.style ?? 'normal',
    weight: values.weight ?? 'normal',
    width: widthInput ?? 'normal',
    unicodeRange: values.unicodeRange ?? 'U+0-10FFFF',
    variant: values.variant ?? 'normal',
    featureSettings: values.featureSettings ?? 'normal',
    variationSettings: values.variationSettings ?? 'normal',
    display: values.display ?? 'auto',
    ascentOverride: values.ascentOverride ?? 'normal',
    descentOverride: values.descentOverride ?? 'normal',
    lineGapOverride: values.lineGapOverride ?? 'normal',
    sizeAdjust: values.sizeAdjust ?? '100%',
  };
  for (const [name, value] of Object.entries(initial)) {
    if (name === 'unicodeRange') {
      const parsed = syntax(() => cssParseUnicodeRanges(value));
      if (parsed) {
        internal.unicodeRange = parsed.serialized;
        internal.matchUnicodeRanges = parsed.ranges;
      }
    } else {
      internal[name] = syntax(() => parseFontDescriptorValue(name, value));
    }
  }
}
function rejectFontFaceSyntax(internal, syntaxFailure) {
  internal.status = 'error';
  internal.loadEvidence.state = 'error';
  internal.loadEvidence.errorName = 'SyntaxError';
  internal.loadEvidence.reason = syntaxFailure instanceof Error ? syntaxFailure.message : String(syntaxFailure);
  const rejection = syntaxFailure && syntaxFailure.name === 'SyntaxError'
    ? syntaxFailure
    : fontSyntaxError(internal.loadEvidence.reason);
  internal.reject(rejection);
}
function loadBinaryFontFace(internal) {
  enqueueFontLoadingTask(() => {
    markFontFaceLoading(internal);
    enqueueFontLoadingTask(() => {
      const parsed = parseFontData(internal.bytes);
      if (parsed.ok) {
        completeFontFace(internal, {
          ok: true,
          source: { sourceKind: 'binary', bytes: internal.bytes, format: parsed.format },
        });
      } else {
        completeFontFace(internal, { ok: false, errorName: 'SyntaxError', reason: parsed.reason });
      }
    });
  });
}

class SandboxFontFace {
  constructor(family, source, descriptors = {}) {
    if (arguments.length < 2) throw new TypeError('FontFace requires family and source arguments');
    if (descriptors !== null && (typeof descriptors !== 'object')) throw new TypeError('FontFace descriptors must be an object');
    const parts = makeFontFacePromiseParts();
    const internal = fontFaceRecord(this, parts, captureFontFaceProvenance());
    fontFaceInternals.set(this, internal);
    let syntaxFailure = null;
    const syntax = (parse) => {
      try {
        return parse();
      } catch (error) {
        if (!syntaxFailure) syntaxFailure = error;
        return '';
      }
    };
    internal.family = syntax(() => cssParseFamilyName(family));
    const binary = copyBufferSource(source);
    if (binary) {
      internal.sourceKind = 'binary';
      internal.bytes = binary;
    } else {
      internal.sourceKind = 'css';
      internal.sourceText = String(source);
      internal.sources = syntax(() => parseFontSrcList(internal.sourceText)) || null;
    }
    readFontFaceDescriptors(internal, descriptors ?? {}, syntax);
    runtimeFontFaces.push(internal);
    if (syntaxFailure) {
      rejectFontFaceSyntax(internal, syntaxFailure);
      return;
    }
    recomputeFontFaceMatching(internal);
    if (internal.sourceKind === 'binary') loadBinaryFontFace(internal);
  }
  get family() { return fontFaceInternals.get(this).family; }
  set family(value) {
    const internal = fontFaceInternals.get(this);
    internal.family = cssParseFamilyName(value);
  }
  get style() { return fontFaceInternals.get(this).style; }
  set style(value) {
    const internal = fontFaceInternals.get(this);
    internal.style = parseFontDescriptorValue('style', value);
    recomputeFontFaceMatching(internal);
  }
  get weight() { return fontFaceInternals.get(this).weight; }
  set weight(value) {
    const internal = fontFaceInternals.get(this);
    internal.weight = parseFontDescriptorValue('weight', value);
    recomputeFontFaceMatching(internal);
  }
  get width() { return fontFaceInternals.get(this).width; }
  set width(value) {
    const internal = fontFaceInternals.get(this);
    internal.width = parseFontDescriptorValue('width', value);
    recomputeFontFaceMatching(internal);
  }
  get stretch() { return this.width; }
  set stretch(value) { this.width = value; }
  get unicodeRange() { return fontFaceInternals.get(this).unicodeRange; }
  set unicodeRange(value) {
    const internal = fontFaceInternals.get(this);
    const parsed = cssParseUnicodeRanges(value);
    internal.unicodeRange = parsed.serialized;
    internal.matchUnicodeRanges = parsed.ranges;
  }
  get variant() { return fontFaceInternals.get(this).variant; }
  set variant(value) { fontFaceInternals.get(this).variant = parseFontDescriptorValue('variant', value); }
  get featureSettings() { return fontFaceInternals.get(this).featureSettings; }
  set featureSettings(value) { fontFaceInternals.get(this).featureSettings = parseFontDescriptorValue('featureSettings', value); }
  get variationSettings() { return fontFaceInternals.get(this).variationSettings; }
  set variationSettings(value) { fontFaceInternals.get(this).variationSettings = parseFontDescriptorValue('variationSettings', value); }
  get display() { return fontFaceInternals.get(this).display; }
  set display(value) { fontFaceInternals.get(this).display = parseFontDescriptorValue('display', value); }
  get ascentOverride() { return fontFaceInternals.get(this).ascentOverride; }
  set ascentOverride(value) { fontFaceInternals.get(this).ascentOverride = parseFontDescriptorValue('ascentOverride', value); }
  get descentOverride() { return fontFaceInternals.get(this).descentOverride; }
  set descentOverride(value) { fontFaceInternals.get(this).descentOverride = parseFontDescriptorValue('descentOverride', value); }
  get lineGapOverride() { return fontFaceInternals.get(this).lineGapOverride; }
  set lineGapOverride(value) { fontFaceInternals.get(this).lineGapOverride = parseFontDescriptorValue('lineGapOverride', value); }
  get sizeAdjust() { return fontFaceInternals.get(this).sizeAdjust; }
  set sizeAdjust(value) { fontFaceInternals.get(this).sizeAdjust = parseFontDescriptorValue('sizeAdjust', value); }
  get status() { return fontFaceInternals.get(this).status; }
  get loaded() { return fontFaceInternals.get(this).promise; }
  load() {
    const internal = fontFaceInternals.get(this);
    internal.loadCalled = true;
    if (internal.loadEvidence.state === 'not-called') internal.loadEvidence.state = internal.status;
    if (!internal.sources || internal.status !== 'unloaded') return internal.promise;
    markFontFaceLoading(internal);
    enqueueFontLoadingTask(() => {
      if (internal.status !== 'loading') return;
      const outcome = chooseFontSource(internal);
      if (outcome.outcome === 'pending') {
        internal.loadEvidence.state = 'loading';
        internal.loadEvidence.reason = outcome.reason;
        return;
      }
      if (outcome.outcome === 'loaded') {
        const source = { ...outcome, sourceKind: outcome.sourceKind };
        delete source.outcome;
        enqueueFontLoadingTask(() => completeFontFace(internal, { ok: true, source }));
      } else {
        enqueueFontLoadingTask(() => completeFontFace(internal, {
          ok: false,
          errorName: 'NetworkError',
          reason: outcome.reason ?? 'no font source could be loaded',
        }));
      }
    });
    return internal.promise;
  }
}
function requireFontFace(face) {
  const internal = fontFaceInternals.get(face);
  if (!internal) throw new TypeError('FontFaceSet operation requires a FontFace object');
  return internal;
}
const FontFaceSetBase = window.EventTarget ?? class {};
class SandboxFontFaceSet extends FontFaceSetBase {
  constructor(initialFaces = []) {
    super();
    const parts = makeFontFacePromiseParts();
    const internal = {
      object: this,
      faces: new Set(),
      loadingFonts: [],
      loadedFonts: [],
      failedFonts: [],
      status: fontEnvironmentReady ? 'loaded' : 'loading',
      stuck: !fontEnvironmentReady,
      readyPromise: parts.promise,
      readyResolve: parts.resolve,
      readyFulfilled: false,
      documentSet: false,
    };
    fontFaceSetInternals.set(this, internal);
    allFontFaceSets.add(this);
    if (fontEnvironmentReady) queueMicrotask(() => {
      internal.readyFulfilled = true;
      parts.resolve(this);
    });
    if (initialFaces && typeof initialFaces[Symbol.iterator] === 'function') {
      for (const face of initialFaces) this.add(face);
    }
  }
  get [Symbol.toStringTag]() { return 'FontFaceSet'; }
  get size() { return fontFaceSetInternals.get(this).faces.size; }
  get status() { return fontFaceSetInternals.get(this).status; }
  get ready() { return fontFaceSetInternals.get(this).readyPromise; }
  add(face) {
    const internal = fontFaceSetInternals.get(this);
    const faceInternal = requireFontFace(face);
    if (internal.faces.has(face)) return this;
    internal.faces.add(face);
    faceInternal.sets.add(internal);
    faceInternal.everAdded = true;
    if (faceInternal.status === 'loading') {
      if (!internal.loadingFonts.length) switchFontSetLoading(internal);
      if (!internal.loadingFonts.includes(face)) internal.loadingFonts.push(face);
    }
    return this;
  }
  delete(face) {
    const internal = fontFaceSetInternals.get(this);
    const faceInternal = fontFaceInternals.get(face);
    if (!internal.faces.has(face)) return false;
    internal.faces.delete(face);
    faceInternal?.sets.delete(internal);
    for (const list of [internal.loadingFonts, internal.loadedFonts, internal.failedFonts]) {
      const index = list.indexOf(face);
      if (index >= 0) list.splice(index, 1);
    }
    if (!internal.loadingFonts.length && internal.status === 'loading') switchFontSetLoaded(internal);
    return true;
  }
  clear() {
    const internal = fontFaceSetInternals.get(this);
    for (const face of Array.from(internal.faces)) {
      internal.faces.delete(face);
      fontFaceInternals.get(face)?.sets.delete(internal);
    }
    internal.loadedFonts.length = 0;
    internal.failedFonts.length = 0;
    if (internal.loadingFonts.length) {
      internal.loadingFonts.length = 0;
      if (internal.status === 'loading') switchFontSetLoaded(internal);
    }
  }
  has(face) { return fontFaceSetInternals.get(this).faces.has(face); }
  forEach(callback, thisArg) {
    fontFaceSetInternals.get(this).faces.forEach((face) => callback.call(thisArg, face, face, this));
  }
  entries() { return fontFaceSetInternals.get(this).faces.entries(); }
  keys() { return fontFaceSetInternals.get(this).faces.keys(); }
  values() { return fontFaceSetInternals.get(this).faces.values(); }
  [Symbol.iterator]() { return this.values(); }
  check(font, text = ' ') {
    if (arguments.length < 1) throw new TypeError('FontFaceSet.check requires a font argument');
    const internal = fontFaceSetInternals.get(this);
    const matched = findMatchingFontFaces(internal, font, String(text));
    if (!matched) return true;
    return matched.faces.every((face) => fontFaceInternals.get(face)?.status === 'loaded');
  }
  load(font, text = ' ') {
    if (arguments.length < 1) throw new TypeError('FontFaceSet.load requires a font argument');
    const internal = fontFaceSetInternals.get(this);
    return new window.Promise((resolve, reject) => {
      enqueueFontLoadingTask(() => {
        let matched;
        try {
          matched = findMatchingFontFaces(internal, font, String(text));
        } catch (error) {
          reject(error);
          return;
        }
        enqueueFontLoadingTask(() => {
          const faces = matched?.faces ?? [];
          for (const face of faces) face.load();
          window.Promise.all(faces.map((face) => face.loaded)).then(resolve, reject);
        });
      });
    });
  }
}
export function installFontLoading() {
  define('FontFace', SandboxFontFace);
  define('FontFaceSet', SandboxFontFaceSet);
  const documentFontFaceSet = new SandboxFontFaceSet();
  fontFaceSetInternals.get(documentFontFaceSet).documentSet = true;
  try {
    Object.defineProperty(window.document, 'fonts', {
      configurable: true,
      enumerable: true,
      get() {
        return documentFontFaceSet;
      },
    });
  } catch { /* document.fonts remains unavailable rather than fabricated */ }
  window.addEventListener('load', () => enqueueFontLoadingTask(completeFontEnvironment), { once: true });
  if (window.document.readyState !== 'loading') enqueueFontLoadingTask(completeFontEnvironment);
}
