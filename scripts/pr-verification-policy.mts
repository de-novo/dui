// Pure event classification and acceptance-matrix policy for PR capture verification (#1041).

export interface PullRequestPair {
  pullRequestNumber: number;
  baseRef: string;
  baseSha: string;
  headSha: string;
  verifierSha: string;
}

export interface PullRequestEventPayload {
  action?: unknown;
  changes?: unknown;
}

export type MetadataField = "body" | "title";

export type EventClassification =
  | { kind: "comparison-required"; reason: string }
  | { kind: "metadata-only-edit"; changedFields: MetadataField[] };

export type PriorAttemptStatus =
  | "queued"
  | "pending"
  | "in_progress"
  | "success"
  | "regression"
  | "inconclusive"
  | "setup_failure"
  | "timeout"
  | "cancelled";

export interface PriorComparisonRecord {
  status: PriorAttemptStatus;
  pair: PullRequestPair;
  trustedProvenance: boolean;
  supersedingAttemptExists: boolean;
}

export interface ReuseEvaluationInput {
  event: PullRequestEventPayload;
  currentPair: PullRequestPair | null;
  atomicTrustedVerdictStore: boolean;
  prior: PriorComparisonRecord | null;
}

export type ReuseDecision =
  | { action: "reuse-proven-pass"; pair: PullRequestPair }
  | { action: "run-comparison"; reason: string }
  | { action: "block-pending-evidence"; reason: string };

const COMMIT_SHA = /^[0-9a-f]{40}$/;
const COMPARISON_ACTIONS = new Set(["opened", "reopened", "synchronize"]);
const METADATA_FIELDS = new Set<string>(["body", "title"]);

function isPlainObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function isValidPair(pair: PullRequestPair | null): pair is PullRequestPair {
  return (
    pair !== null &&
    Number.isInteger(pair.pullRequestNumber) &&
    pair.pullRequestNumber > 0 &&
    pair.baseRef.length > 0 &&
    COMMIT_SHA.test(pair.baseSha) &&
    COMMIT_SHA.test(pair.headSha) &&
    COMMIT_SHA.test(pair.verifierSha)
  );
}

export function pairsEqual(a: PullRequestPair, b: PullRequestPair): boolean {
  return (
    a.pullRequestNumber === b.pullRequestNumber &&
    a.baseRef === b.baseRef &&
    a.baseSha === b.baseSha &&
    a.headSha === b.headSha &&
    a.verifierSha === b.verifierSha
  );
}

export function classifyPullRequestEvent(event: PullRequestEventPayload): EventClassification {
  if (typeof event.action === "string" && COMPARISON_ACTIONS.has(event.action)) {
    return { kind: "comparison-required", reason: `event-action:${event.action}` };
  }
  if (event.action !== "edited") {
    return { kind: "comparison-required", reason: "unexpected-action" };
  }
  if (!isPlainObject(event.changes)) {
    return { kind: "comparison-required", reason: "missing-or-invalid-changes" };
  }
  const keys = Object.keys(event.changes);
  if (keys.length === 0) {
    return { kind: "comparison-required", reason: "empty-changes" };
  }
  if (Object.hasOwn(event.changes, "base") && event.changes.base != null) {
    return { kind: "comparison-required", reason: "base-retarget" };
  }
  const changedFields: MetadataField[] = [];
  for (const key of keys) {
    if (!METADATA_FIELDS.has(key)) {
      return { kind: "comparison-required", reason: `unknown-change-field:${key}` };
    }
    if (event.changes[key] != null) {
      changedFields.push(key as MetadataField);
    }
  }
  if (changedFields.length === 0) {
    return { kind: "comparison-required", reason: "uncertain-metadata-changes" };
  }
  changedFields.sort();
  return { kind: "metadata-only-edit", changedFields };
}

export function evaluateMetadataEditReuse(input: ReuseEvaluationInput): ReuseDecision {
  const classification = classifyPullRequestEvent(input.event);
  if (classification.kind === "comparison-required") {
    return isValidPair(input.currentPair)
      ? { action: "run-comparison", reason: classification.reason }
      : { action: "block-pending-evidence", reason: "missing-comparison-inputs" };
  }
  if (!isValidPair(input.currentPair)) {
    return { action: "block-pending-evidence", reason: "missing-comparison-inputs" };
  }
  if (!input.atomicTrustedVerdictStore) {
    return { action: "run-comparison", reason: "no-atomic-trusted-verdict-store" };
  }
  if (input.prior === null) {
    return { action: "run-comparison", reason: "no-prior-verdict" };
  }
  if (!input.prior.trustedProvenance) {
    return { action: "run-comparison", reason: "untrusted-or-incomplete-provenance" };
  }
  if (input.prior.supersedingAttemptExists) {
    return { action: "run-comparison", reason: "superseding-attempt-exists" };
  }
  if (!pairsEqual(input.prior.pair, input.currentPair)) {
    return { action: "run-comparison", reason: "comparison-inputs-changed" };
  }
  switch (input.prior.status) {
    case "queued":
    case "pending":
    case "in_progress":
      return { action: "block-pending-evidence", reason: "prior-attempt-active" };
    case "regression":
    case "inconclusive":
    case "setup_failure":
    case "timeout":
    case "cancelled":
      return { action: "run-comparison", reason: `prior-attempt-${input.prior.status}` };
    case "success":
      return { action: "reuse-proven-pass", pair: input.currentPair };
  }
}

function sectionLines(yamlText: string, header: string): string[] {
  const lines = yamlText.split(/\r?\n/);
  const start = lines.findIndex((line) => line === header);
  if (start === -1) return [];
  const body: string[] = [];
  for (let i = start + 1; i < lines.length; i += 1) {
    const line = lines[i] ?? "";
    if (line.length > 0 && !line.startsWith(" ") && !line.startsWith("#")) break;
    body.push(line);
  }
  return body;
}

export function checkPrVerificationWorkflowInvariants(yamlText: string): string[] {
  const errors: string[] = [];
  const onBlock = sectionLines(yamlText, "on:").join("\n");
  const typesMatch = onBlock.match(/^\s*types:\s*\[([^\]]+)\]/m);
  const types = new Set(
    (typesMatch?.[1] ?? "")
      .split(",")
      .map((entry) => entry.trim())
      .filter((entry) => entry.length > 0),
  );
  for (const required of ["opened", "reopened", "synchronize", "edited"]) {
    if (!types.has(required)) {
      errors.push(`on.pull_request.types must include '${required}'`);
    }
  }

  const permissionLines = sectionLines(yamlText, "permissions:")
    .map((line) => line.trim())
    .filter((line) => line.length > 0 && !line.startsWith("#"));
  if (permissionLines.length !== 1 || permissionLines[0] !== "contents: read") {
    errors.push("permissions must stay strictly 'contents: read'");
  }

  const concurrencyBlock = sectionLines(yamlText, "concurrency:").join("\n");
  if (
    !/^\s*group:\s*dui-pr-verification-\$\{\{\s*github\.event\.pull_request\.number\s*\}\}\s*$/m.test(
      concurrencyBlock,
    )
  ) {
    errors.push("concurrency.group must remain keyed by github.event.pull_request.number");
  }
  if (!/^\s*cancel-in-progress:\s*true\s*$/m.test(concurrencyBlock)) {
    errors.push("concurrency.cancel-in-progress must remain true");
  }

  const jobsLines = sectionLines(yamlText, "jobs:");
  const verifyStart = jobsLines.findIndex((line) => line === "  verify:");
  if (verifyStart === -1) {
    errors.push("jobs.verify must exist");
  } else {
    const verifyBody: string[] = [];
    for (let i = verifyStart + 1; i < jobsLines.length; i += 1) {
      const line = jobsLines[i] ?? "";
      if (/^ {2}\S/.test(line)) break;
      verifyBody.push(line);
    }
    const stepsStart = verifyBody.findIndex((line) => line === "    steps:");
    const jobHeader = (stepsStart === -1 ? verifyBody : verifyBody.slice(0, stepsStart)).join("\n");
    if (/^ {4}if:/m.test(jobHeader)) {
      errors.push("jobs.verify must not use a job-level 'if:' guard that emits skipped passes");
    }
    if (!/BASE_SHA:\s*\$\{\{\s*github\.event\.pull_request\.base\.sha\s*\}\}/.test(jobHeader)) {
      errors.push("jobs.verify must pass github.event.pull_request.base.sha as BASE_SHA");
    }
    if (!/HEAD_SHA:\s*\$\{\{\s*github\.event\.pull_request\.head\.sha\s*\}\}/.test(jobHeader)) {
      errors.push("jobs.verify must pass github.event.pull_request.head.sha as HEAD_SHA");
    }
  }

  return errors;
}
