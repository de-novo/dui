// SDK type and problem tags use host identity. Rust selects the members,
// the host resolves each reference against the original arguments.
import { configuration } from "./symbol-configurations.mjs";
import { problem, typed, typeOf } from "./inputs.mts";
import { prepareValue } from "./prepare-value.mjs";

export const clearOf = (by, edges) => prepareValue("clear", { by, edges });

function shape(action, args, facts = args) {
  const result = prepareValue(action, facts);
  if (!result) return;
  if (result.reason) return problem(result.reason);
  for (const [key, field] of Object.entries(result.value)) {
    if (field.source) result.value[key] = field.source.reduce((object, name) => object[name], args);
  }
  return typed(result.kind, result.value);
}

export const PREPARED_RECIPES = {
  symbolConfiguration: configuration,
  insetByCorners: (args) => shape("insets", args),
  capsuleCorners: (args) => shape("capsule", args),
  containerRelative: (args, { environment }) => shape("container", args, { container: environment.containerShape }),
  shape: (args, options) => shape("shape", args, {
    args, shape: options.shape, radii: typeOf(args.cornerRadii?.value) === "cornerRadii",
  }),
  cornerSet: (args, { corners, physical }) => {
    const styles = Object.fromEntries(Object.entries(args).map(([name, item]) =>
      [name, typeOf(item.value?.minimum?.value) === "cornerStyle"]));
    return shape("corners", args, { args, corners, physical, styles });
  },
};
