import type { Messages } from "../../i18n/messages";
import { decodeTrustedModel, type Model } from "./modelDocument.ts";

export type ExecutedExpansion = {
  status: "pending" | "executed" | "execution-failed" | "disabled" | "unavailable" | "stale";
  origin?: "run" | "cache";
  mocked?: boolean;
  reason?: string;
  /** Screen verification of an executed result, e.g. `unverified (layout-read-unknown)`. */
  verification?: { status: "unverified"; reason: string };
  language?: string;
  languageSource?: string;
  model?: Model;
};

// A response belongs to one hot revision. Only pending replies may schedule
// another request. Discard obsolete models before attempting to decode them.
export function decodeExecution(raw: unknown, revision: number): ExecutedExpansion {
  const invalid = { status: "unavailable", reason: "execution-response-invalid" } as const;
  if (
    !raw ||
    typeof raw !== "object" ||
    !("execution" in raw) ||
    !raw.execution ||
    typeof raw.execution !== "object"
  )
    return invalid;
  const e = raw.execution as Record<string, unknown>;
  const status = e.status;
  if (status === "stale" || (Number.isSafeInteger(e.modelRevision) && e.modelRevision !== revision))
    return { status: "stale", reason: "source-model-revision-changed" };
  if (
    e.modelRevision !== revision ||
    (status !== "pending" &&
      status !== "executed" &&
      status !== "execution-failed" &&
      status !== "disabled")
  )
    return invalid;
  const reason = typeof e.reason === "string" ? e.reason : undefined;
  if (status === "pending" || status === "disabled") return { status, reason };
  const executed = status === "executed";
  if (e.result !== (executed ? "executed" : "static")) return invalid;
  const next: ExecutedExpansion = {
    status,
    reason,
    language: typeof e.language === "string" ? e.language : undefined,
    languageSource: typeof e.languageSource === "string" ? e.languageSource : undefined,
  };
  if (executed) {
    if ((e.origin !== "run" && e.origin !== "cache") || typeof e.mocked !== "boolean")
      return invalid;
    next.origin = e.origin;
    next.mocked = e.mocked;
    const check = e.verification;
    if (
      check &&
      typeof check === "object" &&
      "status" in check &&
      check.status === "unverified" &&
      "reason" in check &&
      typeof check.reason === "string"
    )
      next.verification = { status: "unverified", reason: check.reason };
  }
  if ("model" in raw || executed) {
    if (!("model" in raw) || !raw.model) return invalid;
    try {
      next.model = decodeTrustedModel(raw.model);
    } catch {
      return { status: "unavailable", reason: "execution-output-invalid" };
    }
  }
  return next;
}

export function executionLabel(t: Messages, result: ExecutedExpansion): string {
  switch (result.status) {
    case "stale":
      return t.executionStale;
    case "pending":
      return t.executionPendingStatic;
    case "disabled":
      return t.executionDisabledModel;
    case "unavailable":
      return t.executionUnavailableModel(result.reason ?? "unknown");
    case "execution-failed":
      return t.executionFailedModel(result.reason ?? "unknown");
    case "executed": {
      const parts = [
        result.verification
          ? t.executedUnverifiedModel(result.verification.reason)
          : t.executedModel,
      ];
      if (result.mocked) parts.push(t.executionMocked);
      if (result.origin === "cache") parts.push(t.executionCached);
      return parts.join(" · ");
    }
  }
}
