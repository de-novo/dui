import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import test from "node:test";
import {
  checkPrVerificationWorkflowInvariants,
  classifyPullRequestEvent,
  evaluateMetadataEditReuse,
  type PriorAttemptStatus,
  type PullRequestPair,
} from "./pr-verification-policy.mts";

const SHA_B1 = "1".repeat(40);
const SHA_B2 = "2".repeat(40);
const SHA_H1 = "a".repeat(40);
const SHA_H2 = "b".repeat(40);

const BASE_PAIR: PullRequestPair = {
  pullRequestNumber: 1041,
  baseRef: "main",
  baseSha: SHA_B1,
  headSha: SHA_H1,
  verifierSha: SHA_B1,
};

const TITLE_EDIT = { action: "edited", changes: { title: { from: "Old title" } } };
const BODY_EDIT = { action: "edited", changes: { body: { from: "Old body" } } };
const TITLE_AND_BODY_EDIT = {
  action: "edited",
  changes: { title: { from: "Old title" }, body: { from: "Old body" } },
};

test("open, reopen, and synchronize always require a fresh comparison", () => {
  for (const action of ["opened", "reopened", "synchronize"]) {
    assert.deepEqual(classifyPullRequestEvent({ action }), {
      kind: "comparison-required",
      reason: `event-action:${action}`,
    });
    assert.deepEqual(
      evaluateMetadataEditReuse({
        event: { action },
        currentPair: BASE_PAIR,
        atomicTrustedVerdictStore: true,
        prior: {
          status: "success",
          pair: BASE_PAIR,
          trustedProvenance: true,
          supersedingAttemptExists: false,
        },
      }),
      { action: "run-comparison", reason: `event-action:${action}` },
    );
  }
});

test("base retarget requires a fresh comparison even with same SHA or combined title/body edits", () => {
  const retargetEvents = [
    {
      action: "edited",
      changes: { base: { ref: { from: "main" }, sha: { from: SHA_B1 } } },
    },
    {
      action: "edited",
      changes: {
        title: { from: "Old" },
        body: { from: "Old body" },
        base: { ref: { from: "release" }, sha: { from: SHA_B1 } },
      },
    },
  ];
  for (const event of retargetEvents) {
    assert.deepEqual(classifyPullRequestEvent(event), {
      kind: "comparison-required",
      reason: "base-retarget",
    });
    assert.deepEqual(
      evaluateMetadataEditReuse({
        event,
        currentPair: BASE_PAIR,
        atomicTrustedVerdictStore: true,
        prior: {
          status: "success",
          pair: BASE_PAIR,
          trustedProvenance: true,
          supersedingAttemptExists: false,
        },
      }),
      { action: "run-comparison", reason: "base-retarget" },
    );
  }
});

test("title-only, body-only, and title+body edits reuse only a proven current pass with atomic trusted storage", () => {
  assert.deepEqual(classifyPullRequestEvent(TITLE_EDIT), {
    kind: "metadata-only-edit",
    changedFields: ["title"],
  });
  assert.deepEqual(classifyPullRequestEvent(BODY_EDIT), {
    kind: "metadata-only-edit",
    changedFields: ["body"],
  });
  assert.deepEqual(classifyPullRequestEvent(TITLE_AND_BODY_EDIT), {
    kind: "metadata-only-edit",
    changedFields: ["body", "title"],
  });

  // Without an atomic trusted verdict store (current workflow under contents: read), reuse is denied.
  assert.deepEqual(
    evaluateMetadataEditReuse({
      event: BODY_EDIT,
      currentPair: BASE_PAIR,
      atomicTrustedVerdictStore: false,
      prior: {
        status: "success",
        pair: BASE_PAIR,
        trustedProvenance: true,
        supersedingAttemptExists: false,
      },
    }),
    { action: "run-comparison", reason: "no-atomic-trusted-verdict-store" },
  );

  // With an atomic trusted store and exact proven pass, reuse is permitted.
  for (const event of [TITLE_EDIT, BODY_EDIT, TITLE_AND_BODY_EDIT]) {
    assert.deepEqual(
      evaluateMetadataEditReuse({
        event,
        currentPair: BASE_PAIR,
        atomicTrustedVerdictStore: true,
        prior: {
          status: "success",
          pair: BASE_PAIR,
          trustedProvenance: true,
          supersedingAttemptExists: false,
        },
      }),
      { action: "reuse-proven-pass", pair: BASE_PAIR },
    );
  }
});

test("edit after base advances on the same ref or head changes must compare the new pair", () => {
  const advancedBase: PullRequestPair = { ...BASE_PAIR, baseSha: SHA_B2, verifierSha: SHA_B2 };
  const changedHead: PullRequestPair = { ...BASE_PAIR, headSha: SHA_H2 };
  const changedRef: PullRequestPair = { ...BASE_PAIR, baseRef: "release/v0.3" };
  const changedPr: PullRequestPair = { ...BASE_PAIR, pullRequestNumber: 1042 };

  for (const currentPair of [advancedBase, changedHead, changedRef, changedPr]) {
    assert.deepEqual(
      evaluateMetadataEditReuse({
        event: BODY_EDIT,
        currentPair,
        atomicTrustedVerdictStore: true,
        prior: {
          status: "success",
          pair: BASE_PAIR,
          trustedProvenance: true,
          supersedingAttemptExists: false,
        },
      }),
      { action: "run-comparison", reason: "comparison-inputs-changed" },
    );
  }
});

test("edit during queued, pending, or active work never produces a substitute pass", () => {
  for (const status of ["queued", "pending", "in_progress"] as const) {
    assert.deepEqual(
      evaluateMetadataEditReuse({
        event: BODY_EDIT,
        currentPair: BASE_PAIR,
        atomicTrustedVerdictStore: true,
        prior: {
          status,
          pair: BASE_PAIR,
          trustedProvenance: true,
          supersedingAttemptExists: false,
        },
      }),
      { action: "block-pending-evidence", reason: "prior-attempt-active" },
    );
  }

  // Late edit racing a push, retarget, or retry (superseding attempt) cannot reuse older green pass.
  assert.deepEqual(
    evaluateMetadataEditReuse({
      event: BODY_EDIT,
      currentPair: BASE_PAIR,
      atomicTrustedVerdictStore: true,
      prior: {
        status: "success",
        pair: BASE_PAIR,
        trustedProvenance: true,
        supersedingAttemptExists: true,
      },
    }),
    { action: "run-comparison", reason: "superseding-attempt-exists" },
  );
});

test("edit after regression, inconclusive, setup failure, timeout, or cancellation never skips or passes", () => {
  const nonPassing: PriorAttemptStatus[] = [
    "regression",
    "inconclusive",
    "setup_failure",
    "timeout",
    "cancelled",
  ];
  for (const status of nonPassing) {
    assert.deepEqual(
      evaluateMetadataEditReuse({
        event: TITLE_AND_BODY_EDIT,
        currentPair: BASE_PAIR,
        atomicTrustedVerdictStore: true,
        prior: {
          status,
          pair: BASE_PAIR,
          trustedProvenance: true,
          supersedingAttemptExists: false,
        },
      }),
      { action: "run-comparison", reason: `prior-attempt-${status}` },
    );
  }
});

test("missing, unknown, mixed, untrusted, or undelivered events are treated conservatively", () => {
  const uncertainEvents = [
    { action: "edited" },
    { action: "edited", changes: null },
    { action: "edited", changes: {} },
    { action: "edited", changes: { title: null } },
    { action: "edited", changes: { body: { from: "x" }, draft: { from: true } } },
    { action: "ready_for_review" },
  ];
  for (const event of uncertainEvents) {
    assert.equal(classifyPullRequestEvent(event).kind, "comparison-required");
    assert.equal(
      evaluateMetadataEditReuse({
        event,
        currentPair: BASE_PAIR,
        atomicTrustedVerdictStore: true,
        prior: {
          status: "success",
          pair: BASE_PAIR,
          trustedProvenance: true,
          supersedingAttemptExists: false,
        },
      }).action,
      "run-comparison",
    );
  }

  // Fork / untrusted provenance cannot authorize reuse.
  assert.deepEqual(
    evaluateMetadataEditReuse({
      event: BODY_EDIT,
      currentPair: BASE_PAIR,
      atomicTrustedVerdictStore: true,
      prior: {
        status: "success",
        pair: BASE_PAIR,
        trustedProvenance: false,
        supersedingAttemptExists: false,
      },
    }),
    { action: "run-comparison", reason: "untrusted-or-incomplete-provenance" },
  );

  // No delivered prior run (e.g. after merge conflict) requires fresh comparison.
  assert.deepEqual(
    evaluateMetadataEditReuse({
      event: BODY_EDIT,
      currentPair: BASE_PAIR,
      atomicTrustedVerdictStore: true,
      prior: null,
    }),
    { action: "run-comparison", reason: "no-prior-verdict" },
  );

  // Missing or unresolvable comparison inputs (e.g. merge conflict) block pending evidence.
  assert.deepEqual(
    evaluateMetadataEditReuse({
      event: BODY_EDIT,
      currentPair: null,
      atomicTrustedVerdictStore: true,
      prior: null,
    }),
    { action: "block-pending-evidence", reason: "missing-comparison-inputs" },
  );
  assert.deepEqual(
    evaluateMetadataEditReuse({
      event: { action: "synchronize" },
      currentPair: { ...BASE_PAIR, baseSha: "not-a-sha" },
      atomicTrustedVerdictStore: true,
      prior: null,
    }),
    { action: "block-pending-evidence", reason: "missing-comparison-inputs" },
  );
});

test("pr-verification.yml preserves retarget coverage, read-only permissions, and non-skipping failure behavior", () => {
  const root = resolve(import.meta.dirname, "..");
  const workflow = readFileSync(join(root, ".github/workflows/pr-verification.yml"), "utf8");
  assert.deepEqual(checkPrVerificationWorkflowInvariants(workflow), []);

  // Verify the guard catches unsafe regressions (removing edited, elevating permissions, or skipping verify).
  const droppedEdited = workflow.replace(
    "types: [opened, reopened, synchronize, edited]",
    "types: [opened, reopened, synchronize]",
  );
  assert.ok(checkPrVerificationWorkflowInvariants(droppedEdited).length > 0);

  const elevatedPermissions = workflow.replace(
    "permissions:\n  contents: read",
    "permissions:\n  contents: read\n  actions: read",
  );
  assert.ok(checkPrVerificationWorkflowInvariants(elevatedPermissions).length > 0);

  const skippedVerify = workflow.replace(
    "  verify:\n    name: Compare base and head captures",
    "  verify:\n    name: Compare base and head captures\n    if: github.event.action != 'edited' || github.event.changes.base != null",
  );
  assert.ok(checkPrVerificationWorkflowInvariants(skippedVerify).length > 0);
});
