// Offline interchange for a single element's resolved facts, in declaration order.
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import Ajv2020 from "ajv/dist/2020.js";
import { convertNativeStyles } from "../../adapters/native-map/style-facts.mjs";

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

export function convertElement(facts, sourceForGroup) {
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
  for (const result of convertNativeStyles(facts, sourceForGroup)) {
    for (const [key, item] of Object.entries(result)) {
      if (!checks[key](item)) throw new Error(ajv.errorsText(checks[key].errors));
      output[key].push(item);
    }
  }
  return output;
}
if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  console.log(JSON.stringify(convertElement(JSON.parse(readFileSync(0, "utf8")))));
}
