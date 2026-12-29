// The live side of the rules around an element. Rust holds every rule and calls
// back for what only the host has: errors with their class, functions, JSON of
// SDK objects and a new handle table for each reader.
import { project } from "./rust.mts";
import { Missing } from "./missing-fact.mts";
import { resolve } from "./observations.mts";

export type Rules = Record<string, (context: any) => any>;
type Reader = Parameters<typeof project>[0];
const errors = { Missing, TypeError, RangeError, Error };
const host = {
  nil: null,
  error: (kind: keyof typeof errors, message: string) => new errors[kind](message),
  isMissing: (error: unknown) => error instanceof Missing,
  serialize: JSON.stringify,
  number: Number,
  list: Array,
  parse: JSON.parse,
  // Only the host can run the iterator of a color.
  rgb: (value: Iterable<unknown>) => {
    const observed = () => ({ value });
    const [r, g, b] = observed().value;
    return [r, g, b];
  },
  rgba: ([r, g, b, a]: Iterable<unknown>) => [r, g, b, a],
  enter: (reader: Reader, ...args: unknown[]) => project(reader, ...args),
  bind:
    (operation: string, held: unknown) =>
    (...args: unknown[]) =>
      around(operation, held, ...args),
};
// Return from Wasm before throwing so that Rust can restore its stack.
export function around(operation: string, held: unknown, ...args: unknown[]): any {
  const reply = project("around_rule", operation, held, args, host);
  if (reply.failed) throw reply.error;
  return reply.value;
}
export const appearance = (family: string, value: unknown) => resolve({ family }, value);
export const plan = (family: string, input: object, context: object) =>
  around("plan", undefined, family, input, context);
export const {
  appleFilterRules,
  appleImageRules,
  appleSizeRules,
  appleViewRules,
  appleWeightRules,
  appleStrokeRules,
  appleChoices,
}: Record<string, Rules> = around("views.tables", undefined);
