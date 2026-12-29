// FontFace and FontFaceSet.
import { rules, fontActions as action, fontDescriptors } from "../worker-rules.mts";
import { define, window } from "../host/sandbox.mjs";
import { captureGeneratedFrame } from "../provenance/elements.mjs";
import { lookupOriginal } from "../provenance/source-maps.mjs";
import { parseFontData } from "./font-binary.mts";
import {
  cssParseFamilyName,
  cssParseUnicodeRanges,
  fontSyntaxError,
  parseFontDescriptorValue,
  parseFontShorthand,
  parseFontSrcList,
} from "./font-descriptors.mts";
import {
  allFontFaceSets,
  completeFontEnvironment,
  completeFontFace,
  enqueueFontLoadingTask,
  fontEnvironmentReady,
  fontFaceInternals,
  fontFaceSetInternals,
  makeFontFacePromiseParts,
  markFontFaceLoading,
  runtimeFontFaces,
  transition,
  update,
  type Face,
  type FaceSet,
} from "./font-face-state.mts";
import { chooseFontSource, copyBufferSource } from "./font-loading.mts";
import { type Descriptor, bindFontMatching, descriptorInputs, readRange } from "./font-handles.mts";

const findMatchingFontFaces = bindFontMatching(parseFontShorthand, fontFaceInternals);

let fontFaceSequence = 0;

function captureFontFaceProvenance() {
  const generated = captureGeneratedFrame();
  if (!generated) return null;
  const original = lookupOriginal(generated.file, generated.line, generated.column);
  return { generated, ...(original ? { original } : {}) };
}

function fontFaceRecord(
  face: SandboxFontFace,
  parts: ReturnType<typeof makeFontFacePromiseParts<SandboxFontFace>>,
  provenance: unknown,
): Face {
  return {
    object: face,
    sequence: (fontFaceSequence += 1),
    family: "",
    sourceKind: "css",
    sourceText: null,
    bytes: null,
    sources: null,
    status: "unloaded",
    promise: parts.promise,
    resolve: parts.resolve,
    reject: parts.reject,
    sets: new Set(),
    everAdded: false,
    loadCalled: false,
    loadEvidence: { state: "not-called", attempts: [] },
    provenance,
    ...(Object.fromEntries(fontDescriptors) as Record<Descriptor, string>),
  };
}
function readFontFaceDescriptors(
  internal: Face,
  values: Record<string, unknown>,
  syntax: <T>(parse: () => T) => T | "",
) {
  for (const [name, value, initial] of descriptorInputs(values)) {
    internal[name] =
      syntax(() =>
        name === "unicodeRange"
          ? cssParseUnicodeRanges(value)
          : parseFontDescriptorValue(name, value),
      ) || initial;
  }
}
function rejectFontFaceSyntax(internal: Face, syntaxFailure: unknown) {
  transition(internal, action.SYNTAX);
  internal.constructorErrorName = "SyntaxError";
  internal.loadEvidence.errorName = internal.constructorErrorName;
  internal.loadEvidence.reason =
    syntaxFailure instanceof Error ? syntaxFailure.message : String(syntaxFailure);
  const rejection =
    syntaxFailure &&
    typeof syntaxFailure === "object" &&
    "name" in syntaxFailure &&
    syntaxFailure.name === "SyntaxError"
      ? syntaxFailure
      : fontSyntaxError(internal.loadEvidence.reason);
  internal.reject(rejection);
}
function loadBinaryFontFace(internal: Face) {
  enqueueFontLoadingTask(() => {
    markFontFaceLoading(internal, action.BINARY);
    enqueueFontLoadingTask(() => {
      const parsed = parseFontData(internal.bytes!);
      if (parsed.ok) {
        completeFontFace(internal, {
          ok: true,
          source: { sourceKind: "binary", bytes: internal.bytes!, format: parsed.format },
        });
      } else {
        completeFontFace(internal, { ok: false, errorName: "SyntaxError", reason: parsed.reason });
      }
    });
  });
}

export class SandboxFontFace {
  // The generated descriptor accessors below supply the stretch alias target.
  declare width: string;

  constructor(family: unknown, source: unknown, descriptors: Record<string, unknown> | null = {}) {
    if (arguments.length < 2) throw new TypeError("FontFace requires family and source arguments");
    if (descriptors !== null && typeof descriptors !== "object")
      throw new TypeError("FontFace descriptors must be an object");
    const parts = makeFontFacePromiseParts<SandboxFontFace>();
    const internal = fontFaceRecord(this, parts, captureFontFaceProvenance());
    fontFaceInternals.set(this, internal);
    let syntaxFailure: unknown = null;
    const syntax = <T,>(parse: () => T) => {
      try {
        return parse();
      } catch (error) {
        if (!syntaxFailure) syntaxFailure = error;
        return "";
      }
    };
    internal.family = syntax(() => cssParseFamilyName(family));
    const binary = copyBufferSource(source);
    if (binary) {
      internal.sourceKind = "binary";
      internal.bytes = binary;
    } else {
      internal.sourceKind = "css";
      internal.sourceText = String(source);
      internal.sources = syntax(() => parseFontSrcList(internal.sourceText)) || null;
    }
    readFontFaceDescriptors(internal, descriptors ?? {}, syntax);
    runtimeFontFaces.push(internal);
    if (syntaxFailure) {
      rejectFontFaceSyntax(internal, syntaxFailure);
      return;
    }
    if (internal.sourceKind === "binary") loadBinaryFontFace(internal);
  }
  get family() {
    return fontFaceInternals.get(this)!.family;
  }
  set family(value) {
    const internal = fontFaceInternals.get(this)!;
    internal.family = cssParseFamilyName(value);
  }
  get stretch() {
    return this.width;
  }
  set stretch(value) {
    this.width = value;
  }
  get status() {
    return fontFaceInternals.get(this)!.status;
  }
  get loaded() {
    return fontFaceInternals.get(this)!.promise;
  }
  load() {
    const internal = fontFaceInternals.get(this)!;
    internal.loadCalled = true;
    if (internal.loadEvidence.state === "not-called") internal.loadEvidence.state = internal.status;
    if (!markFontFaceLoading(internal, action.CALL)) return internal.promise;
    enqueueFontLoadingTask(() => {
      if (internal.status !== "loading") return;
      const outcome = chooseFontSource(internal);
      if (outcome.outcome === "pending") {
        internal.loadEvidence.state = "loading";
        internal.loadEvidence.reason = outcome.reason;
        return;
      }
      if (outcome.outcome === "loaded") {
        const { outcome: _outcome, ...source } = outcome;
        enqueueFontLoadingTask(() => completeFontFace(internal, { ok: true, source }));
      } else {
        enqueueFontLoadingTask(() =>
          completeFontFace(internal, {
            ok: false,
            errorName: "NetworkError",
            reason: outcome.reason ?? "no font source could be loaded",
          }),
        );
      }
    });
    return internal.promise;
  }
}
// Derive browser accessors from the same descriptor list used by the
// constructor. Property access still goes through the original live face.
for (const [key] of fontDescriptors) {
  const name = key as Descriptor;
  Object.defineProperty(SandboxFontFace.prototype, name, {
    configurable: true,
    get(this: SandboxFontFace) {
      const value = fontFaceInternals.get(this)![name];
      return name === "unicodeRange" ? readRange(value, true) : value;
    },
    set(this: SandboxFontFace, value: unknown) {
      fontFaceInternals.get(this)![name] =
        name === "unicodeRange"
          ? cssParseUnicodeRanges(value)
          : parseFontDescriptorValue(name, value);
    },
  });
}
function requireFontFace(face: SandboxFontFace) {
  const internal = fontFaceInternals.get(face);
  if (!internal) throw new TypeError("FontFaceSet operation requires a FontFace object");
  return internal;
}
const FontFaceSetBase = window.EventTarget;
export class SandboxFontFaceSet extends FontFaceSetBase {
  declare onloading?: (event: Event) => void;
  declare onloadingdone?: (event: Event) => void;
  declare onloadingerror?: (event: Event) => void;
  constructor(initialFaces: Iterable<SandboxFontFace> = []) {
    super();
    const parts = makeFontFacePromiseParts<SandboxFontFaceSet>();
    const internal: FaceSet = {
      object: this,
      faces: new Set(),
      handle: rules.dui_font_set(fontEnvironmentReady),
      readyPromise: parts.promise,
      readyResolve: parts.resolve,

      documentSet: false,
    };
    fontFaceSetInternals.set(this, internal);
    allFontFaceSets.add(this);
    if (fontEnvironmentReady)
      queueMicrotask(() => {
        update(internal, action.FULFILLED);
        parts.resolve(this);
      });
    if (initialFaces && typeof initialFaces[Symbol.iterator] === "function") {
      for (const face of initialFaces) this.add(face);
    }
  }
  get [Symbol.toStringTag]() {
    return "FontFaceSet";
  }
  get size() {
    return fontFaceSetInternals.get(this)!.faces.size;
  }
  get status() {
    return rules.dui_font_busy(fontFaceSetInternals.get(this)!.handle) ? "loading" : "loaded";
  }
  get ready() {
    return fontFaceSetInternals.get(this)!.readyPromise;
  }
  add(face: SandboxFontFace) {
    const internal = fontFaceSetInternals.get(this)!;
    const faceInternal = requireFontFace(face);
    if (internal.faces.has(face)) return this;
    internal.faces.add(face);
    faceInternal.sets.add(internal);
    faceInternal.everAdded = true;
    if (faceInternal.status === "loading") update(internal, action.BEGIN, faceInternal);
    return this;
  }
  delete(face: SandboxFontFace) {
    const internal = fontFaceSetInternals.get(this)!;
    const faceInternal = fontFaceInternals.get(face);
    if (!internal.faces.has(face)) return false;
    internal.faces.delete(face);
    faceInternal?.sets.delete(internal);
    update(internal, action.REMOVE, faceInternal);
    return true;
  }
  clear() {
    const internal = fontFaceSetInternals.get(this)!;
    for (const face of Array.from(internal.faces)) {
      internal.faces.delete(face);
      fontFaceInternals.get(face)?.sets.delete(internal);
    }
    update(internal, action.CLEAR);
  }
  has(face: SandboxFontFace) {
    return fontFaceSetInternals.get(this)!.faces.has(face);
  }
  forEach(
    callback: (item: SandboxFontFace, key: SandboxFontFace, set: SandboxFontFaceSet) => void,
    thisArg: unknown,
  ) {
    fontFaceSetInternals
      .get(this)!
      .faces.forEach((face) => callback.call(thisArg, face, face, this));
  }
  entries() {
    return fontFaceSetInternals.get(this)!.faces.entries();
  }
  keys() {
    return fontFaceSetInternals.get(this)!.faces.keys();
  }
  values() {
    return fontFaceSetInternals.get(this)!.faces.values();
  }
  [Symbol.iterator]() {
    return this.values();
  }
  check(font: unknown, text = " ") {
    if (arguments.length < 1) throw new TypeError("FontFaceSet.check requires a font argument");
    const internal = fontFaceSetInternals.get(this)!;
    const matched = findMatchingFontFaces(internal, font, String(text));
    if (!matched) return true;
    return matched.faces.every((face) => fontFaceInternals.get(face)?.status === "loaded");
  }
  load(font: unknown, text = " ") {
    if (arguments.length < 1) throw new TypeError("FontFaceSet.load requires a font argument");
    const internal = fontFaceSetInternals.get(this)!;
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
  define("FontFace", SandboxFontFace);
  define("FontFaceSet", SandboxFontFaceSet);
  const documentFontFaceSet = new SandboxFontFaceSet();
  fontFaceSetInternals.get(documentFontFaceSet)!.documentSet = true;
  try {
    Object.defineProperty(window.document, "fonts", {
      configurable: true,
      enumerable: true,
      get() {
        return documentFontFaceSet;
      },
    });
  } catch {
    /* document.fonts remains unavailable rather than fabricated */
  }
  window.addEventListener("load", () => enqueueFontLoadingTask(completeFontEnvironment), {
    once: true,
  });
  if (window.document.readyState !== "loading") enqueueFontLoadingTask(completeFontEnvironment);
}
