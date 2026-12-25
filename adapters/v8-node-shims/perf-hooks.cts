// Leaving with step C: `node:perf_hooks` gives the global performance object.
import { withAbsent } from "./host.cts";

const exported = withAbsent("perf_hooks", {
  get performance() {
    return globalThis.performance;
  },
});
export = exported;
