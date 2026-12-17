import assert from "node:assert/strict";
import { test } from "node:test";
import { MESSAGES } from "../src/i18n/messages.ts";
import { decodeExecution, executionLabel } from "../src/features/model/executionStatus.ts";

const model = { schemaVersion: 1, files: [], components: [{ id: "orders" }] };
const execution = {
  status: "executed",
  result: "executed",
  modelRevision: 2,
  origin: "run",
  mocked: false,
};
const decode = (overrides: Record<string, unknown> = {}) =>
  decodeExecution({ execution: { ...execution, ...overrides }, model }, 2);

test("only the active revision can replace the static card or schedule a poll", () => {
  for (const status of ["pending", "executed", "execution-failed", "disabled", "stale"]) {
    const old = decode({ status, modelRevision: 1 });
    assert.equal(old.status, "stale");
    assert.equal(old.model, undefined);
  }
  assert.equal(decode({ status: "stale" }).status, "stale");
  assert.equal(decode({ status: "pending", result: "static" }).status, "pending");
  assert.equal(decode({ status: "pending", result: "static" }).model, undefined);
  assert.equal(decode({ status: "disabled", result: "static" }).model, undefined);
  assert.equal(decode().model, model);
});

test("invalid, ambiguous or missing results stop polling and never replace the model", () => {
  for (const result of [
    decode({ status: "unknown" }),
    decode({ modelRevision: undefined }),
    decode({ mocked: "false" }),
    decode({ origin: "other" }),
    decode({ result: "static" }),
    decodeExecution({ execution }, 2),
    decodeExecution({ execution, model: {} }, 2),
    decodeExecution(null, 2),
  ]) {
    assert.equal(result.status, "unavailable");
    assert.equal(result.model, undefined);
  }
});

test("cards share localized cache and mock qualifiers while retaining verification", () => {
  for (const t of Object.values(MESSAGES)) {
    assert.equal(executionLabel(t, decode()), t.executedModel);
    assert.equal(executionLabel(t, decode({ status: "stale" })), t.executionStale);
    for (const origin of ["cache", "run"])
      for (const mocked of [true, false]) {
        const value = decode({
          origin,
          mocked,
          verification: { status: "unverified", reason: "layout-read-unknown" },
          evidence: { session: "private-value" },
        });
        const label = executionLabel(t, value);
        assert.ok(label.includes(t.executedUnverifiedModel("layout-read-unknown")));
        assert.equal(label.includes(t.executionCached), origin === "cache");
        assert.equal(label.includes(t.executionMocked), mocked);
        assert.ok(!JSON.stringify(value).includes("private-value"));
      }
  }
});

test("a labelled failure may carry a current static fallback", () => {
  const reply = decode({
    status: "execution-failed",
    result: "static",
    reason: "missing",
    origin: null,
  });
  assert.equal(reply.model, model);
  assert.equal(reply.origin, undefined);
  assert.equal(executionLabel(MESSAGES.en, reply), MESSAGES.en.executionFailedModel("missing"));
});
