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
  let batch: Request[] = [];
  for (const outcome of ["answered", "failed", "pending"] as const) {
    const ledger = network[outcome];
    const push = ledger.push.bind(ledger);
    Object.defineProperty(ledger, "push", {
      value(...entries: NetworkFact[]) {
        for (const entry of entries) {
          if (entry.type === "fetch" || entry.type === "XMLHttpRequest") {
            const source = entry.source;
            batch.push({
              outcome,
              source:
                source === "declared" || source === "state" || source === "local-file"
                  ? source
                  : "other",
              ledgerIndex: outcome === "pending" ? undefined : ledger.length,
              httpStatus: outcome === "answered" ? entry.status : undefined,
            });
          }
          push(entry);
        }
        return ledger.length;
      },
    });
  }
  // The final time selection can occur during serialization. Do not discard
  // the batch until the next dispatch actually starts.
  return {
    snapshot: () => batch.slice(),
    advance: () => {
      batch = [];
    },
  };
}
