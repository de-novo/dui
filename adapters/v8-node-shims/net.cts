// Leaving with step C: `node:net` has no use in dui's sandbox. Its names load, and each throws
// with its name when used.
import { withAbsent } from "./host.cts";

const exported = withAbsent("net", {});
export = exported;
