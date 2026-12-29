// Shared with the Apple archive replays and Android readers.
import assert from "node:assert/strict";
import fs from "node:fs";
import type { Node } from "./proof.mts";
export const sizes = [
  [390, 844],
  [1440, 920],
] as const;
export const family = "Droid Sans Fallback";
export const read = (file: string) => JSON.parse(fs.readFileSync(file, "utf8"));
export function wrongFace(root: Node, face: string, id = "case.0") {
  const changed = structuredClone(root);
  const node = id
    .split(".")
    .slice(1)
    .reduce((parent, pos) => parent.children[Number(pos)], changed);
  assert.equal(node.id, id);
  const name = node.style.find((d) => d.property === "fontFamily");
  assert.ok(name);
  name.value.value = face;
  return changed;
}
