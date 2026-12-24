// What the document loaded from its server, by address and digest. Whoever keeps a picture of the
// document can tell from this list, without running it again, whether the server answers something
// else by now.
import { sha256Hex } from "../host/digest.mjs";

export type ServedInput = { url: string; destination: string; sha256: string | null };

const inputs = new Map<string, ServedInput>();

/** Notes the latest answer for `url`; a body of null means that the server refused. */
export function noteServedInput(url: string, destination: string, body: Uint8Array | null) {
  const sha256 = body ? sha256Hex(body) : null;
  inputs.set(`${destination} ${url}`, { url, destination, sha256 });
}

export function servedInputs(): ServedInput[] {
  return [...inputs.values()];
}
