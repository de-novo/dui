// Offline interchange for a single element's resolved facts, in declaration order.
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { Ajv2020 } from "ajv/dist/2020.js";
import {
  convertNativeStyles,
  inputWrites,
  prepareOptionalRecord,
  ruleFor,
  unresolvedValue,
} from "./style-facts.mts";
import { alignmentDimensions } from "./geometry.mts";
import { controlScreen } from "./controls.mts";
import { argumentNames, definingInput, filterChain, readElements } from "./inputs.mts";
import { withSurroundings } from "./surroundings.mts";
import { resolve } from "./observations.mts";
import { composeModifiers, arrangeModifiers } from "./modifiers.mts";
import {
  checkedSdkFact,
  factProblem,
  fitArguments,
  resolveValues,
  withDeclared,
} from "./native-values.mts";
import { checkedProject } from "./rust.mts";

const schema = JSON.parse(
  readFileSync(new URL("../../schemas/source-model.v1.schema.json", import.meta.url), "utf8"),
);
const ajv = new Ajv2020({ strict: false });
ajv.addSchema(schema);
const validate = (name: string) => ajv.getSchema(schema.$id + "#/$defs/" + name)!;
export const validateNode = (value: unknown) => validate("node")(value);
const source = validate("styleSource");
const checks = {
  style: validate("styleDeclaration"),
  unresolvedStyle: validate("unresolvedStyle"),
};

type Source = {
  syntax: string;
  text: string;
  location: { file: string; line: number; column: number; start: number; end: number };
};
type Fact = {
  platform: string;
  path: string;
  from: Source;
  value?: unknown;
  unit?: string;
  on?: string;
  state?: string;
};
type Output = {
  style: { property: string; value: { kind: string; value?: unknown }; from: Source }[];
  unresolvedStyle: { reason: string }[];
};

type ElementOutput = Output & { parts?: (Output & { on?: string; state?: string })[] };
type Join = (...args: any[]) => Source;
const ports = {
  source,
  alignmentDimensions,
  checkedSdkFact,
  prepareOptionalRecord,
  withSurroundings,
  readElements,
  definingInput,
  argumentNames,
  ruleFor,
  fitArguments,
  withDeclared,
  convertNativeStyles,
  resolveValues,
  factProblem,
  resolve,
  arrangeModifiers,
  composeModifiers,
  filterChain,
  inputWrites,
  unresolvedValue,
  serialize: JSON.stringify,
  fail(message: string) {
    throw new Error(message);
  },
  validate(key: keyof typeof checks, value: unknown) {
    const check = checks[key];
    if (!check(value)) throw new Error(ajv.errorsText(check.errors));
  },
  declared: (facts: Fact[]) => project("declared", facts),
  convertElement,
  controlScreen,
};
function project(op: string, a: unknown, b?: unknown, c?: unknown): any {
  return checkedProject("offline_styles", op, a, b, c, ports);
}
export function convertElements(
  elements: Fact[][],
  sourceForGroup?: Join,
  options: Record<string, unknown> = {},
): ElementOutput[] {
  return project("elements", elements, sourceForGroup, options);
}
export function convertElement(
  facts: Fact[],
  sourceForGroup?: Join,
  options: Record<string, unknown> = {},
): ElementOutput {
  return project("one", facts, sourceForGroup, options);
}
export function foldSelection(output: ElementOutput): ElementOutput {
  return project("selection", output);
}
function runConversion() {
  const input = JSON.parse(readFileSync(0, "utf8"));
  console.log(JSON.stringify(project("cli", input, process.argv.includes("--state"))));
}
export function runIfMain(url: string) {
  if (process.argv[1] && pathToFileURL(process.argv[1]).href === url) runConversion();
}
runIfMain(import.meta.url);
