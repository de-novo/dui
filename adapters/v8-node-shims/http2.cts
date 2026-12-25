// Leaving with step C: `node:http2` has no use in dui's sandbox. Its names load, and each throws
// with its name when used.
import { withAbsent } from "./host.cts";

const exported = withAbsent("http2", {});
export = exported;
