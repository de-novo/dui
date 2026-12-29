// What the document loaded from its server, by address and digest. Whoever keeps a picture of the
// document can tell from this list, without running it again, whether the server answers something
// else by now.
import { appendFileSync } from "node:fs";
import { sha256Hex } from "../host/digest.mjs";
import { out } from "../host/options.mts";

export type ServedInput = { url: string; destination: string; sha256: string | null };

import { putUnits, resourceResult, rules } from "../worker-rules.mts";

/** Notes the latest answer for `url`; a body of null means that the server refused. */
export function noteServedInput(url: string, destination: string, body: Uint8Array | null) {
  const sha256 = body ? sha256Hex(body) : null;
  const input = { url, destination, sha256 };
  putUnits([destination, sha256, url].join("\0"));
  rules.dui_resource_note();
  // A page that never comes to rest is ended from outside and reports nothing itself.
  appendFileSync(`${out}.inputs`, `${JSON.stringify(input)}\n`);
}

export function servedInputs(): ServedInput[] {
  const fields = resourceResult(rules.dui_resource_inputs()).split("\0");
  const rows: ServedInput[] = [];
  for (let i = 0; i + 2 < fields.length; i += 3)
    rows.push({ destination: fields[i], url: fields[i + 1], sha256: fields[i + 2] || null });
  return rows;
}
