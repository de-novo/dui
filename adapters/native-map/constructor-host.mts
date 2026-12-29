// SDK WeakMaps, JS cloning and iteration belong to the calling process.
import { problem, problemOf, systemMetrics, typed, typeOf } from "./inputs.mts";
import { call, checkedProject } from "./rust.mts";
export const request = (constructor: string, value: unknown) =>
  call({ constructor, value }) ?? undefined;
export const constructorPorts = {
  request,
  problem,
  problemOf,
  systemMetrics,
  typed,
  typeOf,
  number: Number,
  clone: structuredClone,
  points: ({ points }: { points: unknown }) => points,
  unit: (arg: { unit?: unknown }) => arg.unit,
  items: (known: Iterable<unknown>) => [...known],
  endsWith: (fact: { path?: string }, suffix: string) => fact.path?.endsWith(suffix),
  cycle: () => {
    throw new RangeError("Maximum call stack size exceeded");
  },
};
function operation(name: string) {
  return (args: object, context: unknown) =>
    checkedProject("sdk_constructor", name, args, context, constructorPorts);
}
export const bind = operation("bind"),
  withDeclared = operation("defaults"),
  fitArguments = operation("fit");
