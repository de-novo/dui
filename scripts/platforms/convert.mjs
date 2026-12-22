// Offline interchange for a single element's resolved facts, in declaration order.
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import Ajv2020 from "ajv/dist/2020.js";
import { convertNativeStyles, inputWrites } from "../../adapters/native-map/style-facts.mjs";

const schema = JSON.parse(
  readFileSync(new URL("../../schemas/source-model.v1.schema.json", import.meta.url), "utf8"),
);
const ajv = new Ajv2020({ strict: false });
ajv.addSchema(schema);
const validate = (name) => ajv.getSchema(schema.$id + "#/$defs/" + name);
const source = validate("styleSource");
const checks = {
  style: validate("styleDeclaration"),
  unresolvedStyle: validate("unresolvedStyle"),
};

// Source order of XML attributes carries no meaning. The SDK instead documents which
// attribute wins when several set one property. Order each property's declarations by
// that precedence. A tie between different attributes, or an unresolved attribute that
// would win, leaves the property unresolved instead of letting source order decide.
function orderByPrecedence(results) {
  const byProperty = new Map();
  const unresolved = [];
  for (const result of results) {
    if (result.style) {
      const list = byProperty.get(result.style.property) ?? [];
      byProperty.set(result.style.property, list);
      list.push(result);
    } else unresolved.push(result);
  }
  const blocked = new Map();
  for (const { input } of unresolved)
    for (const { property, precedence } of inputWrites(input))
      blocked.set(property, Math.max(blocked.get(property) ?? -Infinity, precedence));
  const ordered = [];
  for (const [property, list] of byProperty) {
    list.sort((a, b) => a.precedence - b.precedence);
    const top = list.at(-1).precedence;
    const winners = list.filter((r) => r.precedence === top);
    const tie = new Set(winners.map((r) => r.input)).size > 1;
    if (tie || (blocked.get(property) ?? -Infinity) >= top) {
      const reason = tie
        ? "Unordered attributes set this property and the SDK documents no precedence"
        : "An attribute that takes precedence for this property is unresolved";
      for (const { style } of winners) unresolved.push({ unresolvedStyle: { ...style.from, reason } });
    } else ordered.push(...list);
  }
  return [...ordered, ...unresolved];
}

export function convertElement(facts, sourceForGroup, { unordered = false } = {}) {
  if (!Array.isArray(facts)) throw new Error("Expected an array of native style facts");
  const output = { style: [], unresolvedStyle: [] };
  for (const fact of facts) {
    if (
      !fact ||
      typeof fact.platform !== "string" ||
      !fact.platform ||
      fact.platform.includes("/") ||
      typeof fact.path !== "string" ||
      !fact.path ||
      !source(fact.from) ||
      fact.from.location.end < fact.from.location.start
    )
      throw new Error("Invalid native source fact");
  }
  let results = convertNativeStyles(facts, sourceForGroup);
  if (unordered) results = orderByPrecedence(results);
  for (const result of results) {
    for (const key of ["style", "unresolvedStyle"]) {
      const item = result[key];
      if (!item) continue;
      if (!checks[key](item)) throw new Error(ajv.errorsText(checks[key].errors));
      output[key].push(item);
    }
  }
  return output;
}
if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  console.log(JSON.stringify(convertElement(JSON.parse(readFileSync(0, "utf8")))));
}
