import assert from "node:assert/strict";
import { test } from "node:test";
import { parsedExpression, type UnparsedDeclarations } from "./unparsed.js";

const UNPARSED: UnparsedDeclarations = {
  "style.textFit=per-line": ["text-fit", "per-line"],
  "style.breakInside=avoid-region": ["break-inside", "avoid-region"],
};

/** The expression evaluated with a `CSS.supports` that parses only `accepted`. */
function parsedWith(cells: string[], accepted: string[]): string[] {
  const CSS = {
    supports: (property: string, value: string) => accepted.includes(`${property}: ${value}`),
  };
  return new Function("CSS", `return ${parsedExpression(cells, UNPARSED)};`)(CSS) as string[];
}

test("a Chrome that parses a declaration fails the cell loudly", () => {
  const cells = ["style.textFit=per-line", "style.breakInside=avoid-region", "style.float=left"];
  assert.deepEqual(parsedWith(cells, []), []);
  assert.deepEqual(parsedWith(cells, ["break-inside: avoid-region"]), [
    "style.breakInside=avoid-region: Chrome now parses break-inside: avoid-region, so the cell can be proven",
  ]);
});
