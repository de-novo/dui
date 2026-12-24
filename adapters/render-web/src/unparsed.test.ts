import assert from "node:assert/strict";
import { test } from "node:test";
import { parsedExpression, unparsedDeclaration, unparsedReason } from "./cell-rows/unparsed.js";

/** The expression evaluated with a `CSS.supports` that parses only `accepted`. */
function parsedWith(cells: string[], accepted: string[]): string[] {
  const CSS = {
    supports: (property: string, value: string) => accepted.includes(`${property}: ${value}`),
  };
  return new Function("CSS", `return ${parsedExpression(cells)};`)(CSS) as string[];
}

test("each value names the exact declaration Chrome does not parse", () => {
  assert.deepEqual(unparsedDeclaration("style.cornerTopLeftShape=continuous"), {
    property: "corner-top-left-shape",
    value: "continuous",
  });
  assert.deepEqual(unparsedDeclaration("style.offsetPositionY=auto"), {
    property: "offset-position",
    value: "normal auto",
  });
  assert.equal(unparsedDeclaration("style.textBoxEdge=text alphabetic"), undefined);
  assert.match(unparsedReason("style.textFit=per-line") ?? "", /text-fit: per-line/);
});

test("a Chrome that parses a declaration fails the cell loudly", () => {
  const cells = ["style.textFit=per-line", "style.breakInside=avoid-region", "style.float=left"];
  assert.deepEqual(parsedWith(cells, []), []);
  assert.deepEqual(parsedWith(cells, ["break-inside: avoid-region"]), [
    "style.breakInside=avoid-region: Chrome now parses break-inside: avoid-region, so the cell can be proven",
  ]);
});
