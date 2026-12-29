import { putUnits, resourceResult, rules } from "../worker-rules.mts";
// Keep the order in which the live ledgers received requests. Only the
// explorer subscribes. The private binding is consumed before any app code.
import { state } from "../host/artifacts.mjs";
import { network, type NetworkFact } from "./ledger.mts";

export const observingReplay =
  (state._duiReplay as { observe?: boolean } | undefined)?.observe === true;

type Request = {
  outcome: "answered" | "failed" | "pending";
  source: string;
  ledgerIndex?: number;
  httpStatus?: number;
};

// Preserve append order across the three live ledgers. Pending records can
// disappear on abort, so never persist a mutable index for them.
export function trackRequests() {
  rules.dui_resource_advance();
  for (const outcome of ["answered", "failed", "pending"] as const) {
    const ledger = network[outcome];
    const push = ledger.push.bind(ledger);
    Object.defineProperty(ledger, "push", {
      value(...entries: NetworkFact[]) {
        for (const entry of entries) {
          putUnits([outcome, entry.type, entry.source].join("\0"));
          rules.dui_resource_observe(ledger.length, entry.status ?? -1);
          push(entry);
        }
        return ledger.length;
      },
    });
  }
  // The final time selection can occur during serialization. Do not discard
  // the batch until the next dispatch actually starts.
  return {
    snapshot: (): Request[] => JSON.parse(resourceResult(rules.dui_resource_snapshot())),
    advance: () => rules.dui_resource_advance(),
  };
}
