// Trace only references in the property and type grammars. A function's
// own argument grammar is not a property accepting the argument directly.
import fs from "node:fs";
import assert from "node:assert/strict";
const read = (f) => JSON.parse(fs.readFileSync(f));
const { modelProperties, styleGaps, summary } = read(
  "rules/support-matrix.v1.json",
);
const { properties, types } = read(
  "crates/dui-css/rules/css-property-values.v1.json",
);
const names = [
  ...new Set(modelProperties.flatMap((r) => r.effectiveChromeCssInputNames)),
].sort();
const direct = new Set(
  modelProperties.flatMap((r) => r.directChromeCssInputNames),
);
const gaps = styleGaps.map((r) => r.cssProperty);
assert.equal(
  new Set([...gaps, ...names]).size,
  summary.chromePropertiesMeasured,
);
function contains(s, kind, visited = new Set()) {
  for (const [, token] of (s ?? "").matchAll(/<([^ >]+)[^>]*>/g)) {
    if (token === kind) return true;
    if (visited.has(token)) continue;
    visited.add(token);
    const target = token.startsWith("'")
      ? properties[token.slice(1, -1)]
      : types[token];
    if (contains(target?.syntax, kind, visited)) return true;
  }
  return false;
}
console.log(
  "Chrome names",
  summary.chromePropertiesMeasured,
  "effective",
  names.length,
  "direct",
  direct.size,
  "no mapping",
  gaps.length,
);
for (const kind of [
  "length",
  "color",
  "number",
  "image",
  "position",
  "angle",
  "time",
]) {
  const accepted = names.filter((name) =>
    contains(properties[name]?.syntax, kind),
  );
  console.log(kind, accepted.length, accepted.join(" "));
}
