// Offline interchange for a single element's resolved facts, in declaration order.
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { Ajv2020 } from "ajv/dist/2020.js";
import { content } from "./content-host.mts";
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
  animation: validate("animation"),
  style: validate("styleDeclaration"),
  unresolvedStyle: validate("unresolvedStyle"),
};
const schemas = {
  check: (key: keyof typeof checks, value: unknown) => checks[key](value),
  problems: (key: keyof typeof checks) => ajv.errorsText(checks[key].errors),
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
/** The live rules around an element. Rust builds and joins them. */
export const modules = content("around.modules.all");
const ports = {
  ...modules.surroundings,
  ...modules.modifiers,
  source,
  validate: (key: string, value: unknown) => content("readers.validate", schemas, key, value),
  convertElement,
};
function project(op: string, a: unknown, b?: unknown, c?: unknown): any {
  return checkedProject("offline_styles", op, a, b, c, ports);
}
export const convertMotion = (facts: unknown[], options: Record<string, unknown>) =>
  project("motion", facts, options);
export function convertElements(
  elements: Fact[][],
  sourceForGroup?: Join,
  options?: Record<string, unknown>,
): ElementOutput[] {
  return project("elements", elements, sourceForGroup, options);
}
export function convertElement(
  facts: Fact[],
  sourceForGroup?: Join,
  options?: Record<string, unknown>,
): ElementOutput {
  return project("one", facts, sourceForGroup, options);
}
const program = {
  fileUrl: (path: string) => pathToFileURL(path).href,
  input: () => JSON.parse(readFileSync(0, "utf8")),
  convert: (input: unknown, state: boolean) => project("cli", input, state),
  motion: (input: unknown) => project("motion-input", input),
  print: (output: unknown) => console.log(JSON.stringify(output)),
};
export const runIfMain = (url: string) => content("readers.main", url, process.argv, program);
runIfMain(import.meta.url);
