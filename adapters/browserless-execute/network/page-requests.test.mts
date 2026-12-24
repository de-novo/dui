// The shared cases of what a selected state says about a request, seen from the page.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { runWorker, type WorkerReport } from "../test-support/run-worker.mjs";

type Answer = {
  status: number;
  headers: [string, string][];
  body: string | null;
  statusText?: string;
  opaque?: boolean;
};
type Ending = "waiting" | { failed: "declared" | "state" };
type Case = {
  name: string;
  state: { resources: Record<string, unknown>; requests?: string };
  request: { url: string; method?: string; body?: string; mode?: string; destination?: string };
  outcome: Ending | "not-stated" | { answer: Answer };
  unanswered?: Ending;
};

const table = new URL("../../../fixtures/page-requests/cases.json", import.meta.url);
const { cases } = JSON.parse(readFileSync(table, "utf8")) as { cases: Case[] };

function run({ state, request }: Case): WorkerReport {
  const { url, method = "GET", mode = "cors", body } = request;
  const asked = JSON.stringify({ method, mode, body });
  const script = `
    fetch(${JSON.stringify(url)}, ${asked}).then(async (response) => {
      const { status, statusText, type } = response;
      const seen = { status, statusText, type, headers: [...response.headers], body: await response.text() };
      document.body.id = encodeURIComponent(JSON.stringify(seen));
    }, () => { document.body.id = "failed"; });`;
  return runWorker(`<!doctype html><html><body><script>${script}</script></body></html>`, {
    state: { environment: state },
  });
}

function assertAnswer(expected: Answer, seen: string) {
  const page = JSON.parse(decodeURIComponent(seen)) as Answer & { type: string };
  if (expected.opaque) {
    assert.deepEqual([page.type, page.status, page.body], ["opaque", 0, ""]);
    return;
  }
  const headers = new Headers(expected.headers);
  assert.deepEqual(
    { ...page, type: undefined },
    {
      status: expected.status,
      statusText: expected.statusText ?? "",
      type: undefined,
      headers: [...headers],
      body: expected.body ?? "",
    },
  );
}

// The page's own code sends the requests here, so the cases of other destinations are left out.
for (const one of cases.filter(({ request }) => (request.destination ?? "fetch") === "fetch")) {
  test(one.name, () => {
    const { html, network } = run(one);
    const seen = /<body id="([^"]*)"/.exec(html)?.[1];
    const { outcome } = one;
    if (typeof outcome === "object" && "answer" in outcome) {
      assert.equal(network.answered[0]?.source, "declared");
      assertAnswer(outcome.answer, seen ?? "");
      return;
    }
    const ending = outcome === "not-stated" ? (one.unanswered ?? "waiting") : outcome;
    if (ending === "waiting") {
      assert.equal(seen, undefined);
      assert.equal(network.pending.length, 1);
    } else {
      assert.equal(seen, "failed");
      assert.equal(network.failed[0]?.source, ending.failed);
    }
  });
}
