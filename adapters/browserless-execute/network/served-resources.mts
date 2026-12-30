// Which file, answer of the state or recorded copy stands at an address: `page/src/network/served.rs`.
// @ts-expect-error jsdom does not declare its Web IDL registry.
import idlUtils from "jsdom/lib/generated/idl/utils.js";
export {
  absoluteRequestUrl,
  bindWindowForResources,
  crossOriginUrl,
  documentBaseUrl,
  executedOrigin,
  fetchLocal,
  remoteResourceEntry,
  resolveLocal,
  resourceEntry,
  stylesheetFetchOwner,
  stylesheetResponseDecision,
} from "../host/page-objects.mts";

// The HTML parser's document mode for a document, or null when jsdom does not expose it.
export function documentParsingMode(document: Document) {
  try {
    const mode = idlUtils.implForWrapper(document)?._mode;
    return mode === "quirks" || mode === "limited-quirks" || mode === "no-quirks" ? mode : null;
  } catch {
    return null;
  }
}
