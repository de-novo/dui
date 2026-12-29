// The host owns live objects and schedules the tasks requested by the Rust set.
import { window } from "../host/sandbox.mjs";
import { enqueueVirtualTask } from "../time/timer-arguments.mts";
import { rules, fontActions as action, fontStatus } from "../worker-rules.mts";
import { fontDomException, type Source } from "./font-descriptors.mts";
import type { Descriptor } from "./font-handles.mts";
import type { SandboxFontFace, SandboxFontFaceSet } from "./font-faces.mts";

export type Loaded = {
  sourceKind: string;
  bytes: Uint8Array;
  format: string;
  url?: string;
  resolvedUrl?: string;
  file?: string;
  finalUrl?: string;
  contentType?: string;
  formatHint?: string;
  sha256?: string;
};
export type Attempt = {
  outcome: "pending" | "failure" | "unsupported" | "unavailable";
  reason: string;
  kind: string;
  url?: string;
  family?: string;
  file?: string;
  sha256?: string;
  bytes?: number;
};
type Completion = { ok: true; source: Loaded } | { ok: false; reason: string; errorName: string };
export type Face = {
  object: SandboxFontFace;
  sequence: number;
  family: string;
  sourceKind: "binary" | "css";
  sourceText: string | null;
  bytes: Uint8Array | null;
  sources: Source[] | null;
  status: "unloaded" | "loading" | "loaded" | "error";
  constructorErrorName?: string;
  sets: Set<FaceSet>;
  everAdded: boolean;
  loadCalled: boolean;
  provenance: unknown;
  loadEvidence: {
    state: string;
    attempts: Attempt[];
    reason?: string;
    errorName?: string;
    source?: Loaded;
  };
} & Record<Descriptor, string> &
  ReturnType<typeof makeFontFacePromiseParts<SandboxFontFace>>;
export type FaceSet = {
  object: SandboxFontFaceSet;
  handle: number;
  faces: Set<SandboxFontFace>;
  documentSet: boolean;
  readyPromise: Promise<SandboxFontFaceSet>;
  readyResolve: (value: SandboxFontFaceSet) => void;
};

export const fontFaceInternals = new WeakMap<SandboxFontFace, Face>();
export const fontFaceSetInternals = new WeakMap<SandboxFontFaceSet, FaceSet>();
export const runtimeFontFaces: Face[] = [];
export const allFontFaceSets = new Set<SandboxFontFaceSet>();
export let fontEnvironmentReady = window.document.readyState !== "loading";

export function makeFontFacePromiseParts<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new window.Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

export function enqueueFontLoadingTask(callback: () => void) {
  enqueueVirtualTask(callback, { delay: 0, kind: "font-loading" });
}

function event(
  set: SandboxFontFaceSet,
  type: "loading" | "loadingdone" | "loadingerror",
  faces: SandboxFontFace[] = [],
) {
  let e: Event;
  try {
    e = new window.Event(type);
  } catch {
    e = { type, target: set, currentTarget: set } as unknown as Event;
  }
  try {
    Object.defineProperty(e, "fontfaces", { value: Object.freeze(faces), configurable: true });
  } catch {
    /* A replaced event constructor can return a frozen object. */
  }
  try {
    set.dispatchEvent(e);
  } catch {
    /* The DOM reports listener errors separately. */
  }
  const handler = set[`on${type}`];
  if (typeof handler === "function") handler.call(set, e);
}

export function update(set: FaceSet, operation: number, face?: Face) {
  const flags = rules.dui_font_update(
    set.handle,
    operation,
    face?.sequence ?? 0,
    fontEnvironmentReady,
  );
  if (flags & action.REPLACE) {
    const parts = makeFontFacePromiseParts<SandboxFontFaceSet>();
    set.readyPromise = parts.promise;
    set.readyResolve = parts.resolve;
  }
  if (flags & action.START) enqueueFontLoadingTask(() => event(set.object, "loading"));
  if (flags & action.FINISH) {
    set.readyResolve(set.object);
    enqueueFontLoadingTask(() => {
      const count = rules.dui_font_events(set.handle);
      const [loaded, ...ids] = new Uint32Array(
        rules.memory.buffer,
        rules.dui_font_indexes(),
        count,
      );
      const handles = new Map(
        Array.from(set.faces, (face) => [fontFaceInternals.get(face)!.sequence, face]),
      );
      const faces = ids.map((id) => handles.get(id)!);
      event(set.object, "loadingdone", faces.slice(0, loaded));
      if (faces.length > loaded) event(set.object, "loadingerror", faces.slice(loaded));
    });
  }
}
export function transition(face: Face, event: number) {
  const previous = fontStatus.indexOf(face.status);
  const next = rules.dui_font_transition(previous, event, !!face.sources);
  if (next === previous) return false;
  face.status = fontStatus[next] as Face["status"];
  face.loadEvidence.state = face.status;
  return true;
}
export function completeFontFace(face: Face, outcome: Completion) {
  if (!transition(face, outcome.ok ? action.RESOLVE : action.REJECT)) return;
  face.loadEvidence.reason = outcome.ok ? undefined : outcome.reason;
  face.loadEvidence.errorName = outcome.ok ? undefined : outcome.errorName;
  if (outcome.ok) {
    face.loadEvidence.source = outcome.source;
    face.resolve(face.object);
  } else face.reject(fontDomException(outcome.reason, outcome.errorName));
  for (const set of face.sets) update(set, outcome.ok ? action.LOADED : action.FAILED, face);
}
export function markFontFaceLoading(face: Face, event: number) {
  if (!transition(face, event)) return false;
  for (const set of face.sets) update(set, action.BEGIN, face);
  return true;
}
export function completeFontEnvironment() {
  fontEnvironmentReady = true;
  for (const set of allFontFaceSets) update(fontFaceSetInternals.get(set)!, action.READY);
}
