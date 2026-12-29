// The live SDK WeakMaps and app objects stay in Node. Rust validates names,
// bounds recursion and projects the selected values onto the same references.
import { constructorPorts } from "./constructor-host.mts";
export { fitArguments, withDeclared } from "./constructor-host.mts";
import { call, checkedProject } from "./rust.mts";
import { hasOnly } from "./inputs.mts";
import { prepareValue } from "./observations.mts";
const ports = {
  ...constructorPorts,
  call,
  hasOnly,
  prepareValue,
  dictionary: Object.create,
  fail: (message: string) => {
    throw new Error(message);
  },
  without: (input: object, key: string) => {
    const result: Record<string, unknown> = { ...input };
    delete result[key];
    return result;
  },
  kind: (value: unknown) => typeof value,
  wellFormed: (value: string & { isWellFormed(): boolean }) => value.isWellFormed(),
};
const project = (name: string, value?: unknown, extra?: unknown) =>
  checkedProject("named_values", name, value, extra, ports, null);
export const nativeValues = new Map<string, object>(project("entries"));
export const clearOf = (by: unknown, edges: unknown) => project("clear", by, edges);
export const checkedSdkFact = (fact: object) => project("checked", fact);
export const resolveValues = (facts: object[]): object[] => project("resolve", facts);
export const factProblem = (fact: object) => project("problem", fact);
export const sdkTags = (value: unknown) => project("tags", value);
