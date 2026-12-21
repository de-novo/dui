// Comparison evidence is independent of alignment, verification exclusions and scoring.
import { createHash } from "node:crypto";
import { compareDeterminismInputs } from "./chrome-reference-determinism.mts";
import { NEVER_SETTLED_TIME_DEPENDENT, type Json } from "./oracle-alignment.mts";

export type ProvenanceArgs = {
  "model-build-sha256"?: string;
  "chrome-build-sha256"?: string;
  "model-width"?: string;
  "model-height"?: string;
};

export const provenanceUsage =
  "[--model-build-sha256 HEX] [--chrome-build-sha256 HEX] [--model-width PX] [--model-height PX]";

function digest(value?: string) {
  return value && /^[a-f0-9]{64}$/i.test(value) ? value.toLowerCase() : null;
}

function dimension(value: unknown) {
  return typeof value === "number" && Number.isFinite(value) && value > 0 ? value : null;
}

// Compare the final path across origins. Retain query and fragment differences without
// copying credentials, query parameters or fragment values into a second artifact.
function route(value: unknown, pathOnly = false) {
  if (typeof value !== "string") return null;
  if (pathOnly && (!value.startsWith("/") || value.startsWith("//"))) return null;
  const url = URL.parse(value, pathOnly ? "https://example.invalid" : undefined);
  if (!url || (url.protocol !== "http:" && url.protocol !== "https:")) return null;
  const suffix = url.search + url.hash;
  return suffix
    ? url.pathname + "?sha256=" + createHash("sha256").update(suffix).digest("hex")
    : url.pathname;
}

function modelPhase(model: Json, component: string, screen?: Json) {
  const codes = new Set((model.diagnostics ?? []).map((item: Json) => item.code));
  if (codes.has(NEVER_SETTLED_TIME_DEPENDENT)) return "unsettled";
  const selection = model.executedDocument?.time?.selection;
  if (
    selection?.kind === "settle" &&
    selection.provenance === "time:settle" &&
    selection.afterSettleMs === 0
  )
    return "settled";
  if (selection?.kind === "time" && selection.afterSettleMs > 0) return "post-settle";
  // The default combined execution can include changes after settle.
  if (model.executedDocument || codes.has("browserless-execution")) return null;
  const root = model.components?.find((entry: Json) => entry.id === component)?.root;
  if (
    root?.tag === "html" &&
    root.location?.file &&
    model.files?.some((file: Json) => file.path === root.location.file && file.language === "html")
  )
    return "initial";
  const preScript =
    screen?.id &&
    (model.documentStyle?.styleEvidence ?? []).some(
      (entry: Json) => entry.screen === screen.id && entry.observed?.includes("unproven-script"),
    );
  return preScript ? "initial" : null;
}

// Report only the reference capture policy and bounded numeric evidence.
// Never copy page-supplied animation names or infer a phase for old dumps.
function referenceStyleAnimations(value: unknown) {
  if (!value || typeof value !== "object" || Array.isArray(value)) return;
  const { mode, finishedTransitions, finishedAnimations, heldAtStart, failed, running } =
    value as Json;
  if (
    mode !== "finish-finite-hold-infinite-at-zero" ||
    ![finishedTransitions, finishedAnimations, heldAtStart, failed, running].every(
      (n) => Number.isSafeInteger(n) && n >= 0,
    )
  )
    return;
  return { mode, finishedTransitions, finishedAnimations, heldAtStart, failed, running };
}

export function comparisonProvenance(
  model: Json,
  component: string,
  chrome: Json,
  options: ProvenanceArgs,
  renderViewport?: { width?: number; height?: number },
) {
  const screens = (model.screens ?? []).filter((entry: Json) => entry.component === component);
  const screen = screens.length === 1 ? screens[0] : undefined;
  const determinism = compareDeterminismInputs(model, chrome);
  const candidate = {
    ...(determinism.model ? { determinism: determinism.model } : {}),
    buildSha256: digest(options["model-build-sha256"]),
    route: model.executedDocument
      ? route(model.executedDocument.url)
      : route(screen?.origin === "inferred" ? undefined : screen?.route, true),
    width: dimension(Number(options["model-width"])),
    height: dimension(Number(options["model-height"])),
    phase: modelPhase(model, component, screen),
  };
  const animations = referenceStyleAnimations(chrome.settle?.styleAnimations);
  const reference = {
    ...(animations ? { styleAnimations: animations } : {}),
    ...(determinism.chrome ? { determinism: determinism.chrome } : {}),
    buildSha256: digest(options["chrome-build-sha256"]),
    route: route(chrome.url),
    width: dimension(chrome.viewport?.width),
    height: dimension(chrome.viewport?.height),
    phase:
      typeof chrome.settle?.settled === "boolean"
        ? chrome.settle.settled
          ? "settled"
          : "unsettled"
        : null,
  };
  const missing: string[] = [];
  const conflicts: string[] = [];
  for (const field of ["buildSha256", "route", "width", "height", "phase"] as const) {
    const a = candidate[field];
    const b = reference[field];
    if (a === null) missing.push("model." + field);
    if (b === null) missing.push("chrome." + field);
    if (a !== null && b !== null && a !== b) conflicts.push(field);
  }
  for (const field of determinism.conflicts) {
    conflicts.push("determinism." + field);
  }
  // Rendering at the reference size does not prove the expansion used that viewport.
  if (renderViewport) {
    for (const axis of ["width", "height"] as const) {
      if (renderViewport[axis] === undefined) continue;
      const size = dimension(renderViewport[axis]);
      if (size === null) missing.push("render." + axis);
      else if ((reference[axis] ?? candidate[axis] ?? size) !== size)
        conflicts.push("render." + axis);
    }
  }
  // Two failed settle attempts cannot establish a common state.
  if (candidate.phase === "unsettled" && reference.phase === "unsettled")
    missing.push("model.settle", "chrome.settle");
  const status = conflicts.length ? "inconsistent" : missing.length ? "insufficient" : "matched";
  return {
    status,
    exploratory: status !== "matched",
    model: candidate,
    chrome: reference,
    determinism,
    missing,
    conflicts,
  };
}

export function provenanceSummary(evidence: ReturnType<typeof comparisonProvenance>) {
  return [
    "provenance " + evidence.status,
    ...(evidence.exploratory ? ["exploratory"] : []),
    ...(evidence.determinism.legacy
      ? ["reference legacy/unseeded"]
      : ["determinism " + evidence.determinism.status]),
    ...(evidence.conflicts.length ? ["conflicts " + evidence.conflicts.join(", ")] : []),
    ...(evidence.missing.length ? ["missing " + evidence.missing.join(", ")] : []),
  ].join("; ");
}
