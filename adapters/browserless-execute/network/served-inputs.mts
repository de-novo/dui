// What the document loaded from its server, by address and digest. Whoever keeps a picture of the
// document can tell from this list, without running it again, whether the server answers something
// else by now.
import { appendFileSync } from "node:fs";
import { sha256Hex } from "../host/digest.mjs";
import { out } from "../host/options.mjs";

export type ServedInput = { url: string; destination: string; sha256: string | null };

const inputs = new Map<string, ServedInput>();

/** Notes the latest answer for `url`; a body of null means that the server refused. */
export function noteServedInput(url: string, destination: string, body: Uint8Array | null) {
  const sha256 = body ? sha256Hex(body) : null;
  const key = `${destination} ${url}`;
  // The list is in the order of the last answers.
  inputs.delete(key);
  const input = { url, destination, sha256 };
  inputs.set(key, input);
  // A page that never comes to rest is ended from outside and reports nothing itself.
  appendFileSync(`${out}.inputs`, `${JSON.stringify(input)}\n`);
}

export function servedInputs(): ServedInput[] {
  return [...inputs.values()];
}
