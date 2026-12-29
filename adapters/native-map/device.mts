// The SDK value, speaker and naming callbacks stay live across nested Wasm calls.
import { project } from "./rust.mts";
import { dates } from "./calendar-interop.mts";
import { plan, returned } from "./observations.mts";
import { composedRule } from "./content.mts";

type Fields = Record<string, any>;
type NameOf = (type: string, names: Fields) => string;
const ports = {
  plan,
  returned,
  composedRule,
  withClockText: dates.bind(undefined, "withClockText"),
  say: (speaker: Fields, word: string) => speaker.say(word),
};
const center = project("device_center");
export const withDeviceParts = (rules: Fields, node: Fields) =>
  project("device_parts", rules, node, ports, center);
export const withRoute = (rules: Fields, node: Fields, nameOf: NameOf) =>
  project("device_route", rules, node, ports, nameOf, null);
export const withImpliedParts = (rules: Fields, node: Fields, nameOf: NameOf) =>
  project("device_bar", rules, node, ports, nameOf, null);
export const composedArguments = (node: Fields, facts: unknown[] = []) =>
  project("device_composed", node, facts, ports);
