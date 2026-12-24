// Leaving with step C: `node:stream/web`. undici reads its classes while it loads; the web streams
// that pages use come from the window, not from here.
import { withAbsent } from "./host.cts";

const exported = withAbsent("stream/web", {});
export = exported;
