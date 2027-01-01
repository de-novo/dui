type Data = Record<string, any>;
// Offline interchange for the motion facts of one element: `{ target, facts, … }` on standard
// input, `{ animations, parts, unresolved }` on standard output. The facts and the other fields are
// those of `motion.native` in crates/dui-native-map.
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { Ajv2020 } from "ajv/dist/2020.js";
import { nativeMotion } from "../../adapters/native-map/content-host.mts";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";
import { pathDataSegments } from "../../adapters/native-map/rust.mts";

const schema = JSON.parse(
  readFileSync(new URL("../../schemas/source-model.v1.schema.json", import.meta.url), "utf8"),
);
const ajv = new Ajv2020({ strict: false });
ajv.addSchema(schema);
const isAnimation = ajv.getSchema(schema.$id + "#/$defs/animation")!;

/** The animations of one element, each checked against the schema of the model. */
export function convertMotion(facts: Data[], options: Data) {
  const result = nativeMotion(facts, {
    convert: convertElement,
    segments: (data: string) => pathDataSegments(data),
    ...options,
  });
  for (const animation of result.animations)
    if (!isAnimation(animation)) throw new Error(ajv.errorsText(isAnimation.errors));
  return result;
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  const { facts, ...options } = JSON.parse(readFileSync(0, "utf8"));
  console.log(JSON.stringify(convertMotion(facts, options)));
}
