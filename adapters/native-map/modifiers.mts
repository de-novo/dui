// Nested callbacks look up SDK inputs and pass through live source references.
import { project } from "./rust.mts";
import { Missing } from "./missing-fact.mts";
import { plan } from "./appearance.mts";
import { resolve } from "./observations.mts";
import { definingInput } from "./inputs.mts";
import { ruleFor, inputWrites } from "./style-facts.mjs";
import { androidValue } from "./android-host.mts";
import { pathOutline, withLayers } from "./drawing.mts";
import { resolveValues } from "./native-values.mjs";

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
const replace = (overlay: boolean) => (context: object) => {
  const rows = project("painted_facts", context, ports, overlay);
  if (rows.error) throw new Missing(rows.error);
  return { instead: new Map(rows) };
};
export const appleBackgroundRules = {
  styledBackground: replace(false),
  paintedOver: replace(true),
};
export const appleMaskRules = {
  layerMask(context: object) {
    const out = project("mask_facts", context, ports);
    if (out.error) throw new Missing(out.error);
    return out;
  },
};
