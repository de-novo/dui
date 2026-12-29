// Nested callbacks look up SDK inputs and pass through live source references.
import { project } from "./rust.mts";
import { plan } from "./appearance.mts";
import { resolve } from "./observations.mts";
import { definingInput, readers } from "./inputs.mts";
import { ruleFor, inputWrites } from "./style-facts.mts";
import { androidValue } from "./android-host.mts";
import { pathOutline, withLayers } from "./drawing.mts";
import { resolveValues } from "./native-values.mts";

const ports = {
  plan,
  resolve,
  definingInput,
  ruleFor,
  inputWrites,
  androidValue,
  pathOutline,
  withLayers,
  resolveValues,
};
export const composeModifiers = (results: object[]) => project("inner_modifiers", results, ports);
export const arrangeModifiers = (results: object[], facts: object[]) =>
  project("outer_modifiers", results, ports, facts);
const painted = (overlay: boolean) => (context: object) =>
  readers("replaced", project("painted_facts", context, ports, overlay));
export const appleBackgroundRules = {
  styledBackground: painted(false),
  paintedOver: painted(true),
};
export const appleMaskRules = {
  layerMask: (context: object) => readers("accept", project("mask_facts", context, ports)),
};
