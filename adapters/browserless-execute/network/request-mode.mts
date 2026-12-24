// A state can say what happens to every request that only a backend can answer: it waits, which shows
// the loading design of a screen, or it fails, which shows the error design. What the build ships and
// what a public address served stay answered: they are parts of the application.
import { state } from "../host/artifacts.mjs";
import { network } from "./ledger.mjs";
import type { RequestFacts } from "./request-facts.mjs";

const mode = state.environment?.requests;

export const requestsWait = mode === "waiting";
export const requestsFail = mode === "failed";

/** Records a request that fails because the state says so. */
export function recordStateFailure(type: string, url: string, facts: RequestFacts, reason: string) {
  network.failed.push({ url, type, method: facts.method, source: "state", reason });
}
