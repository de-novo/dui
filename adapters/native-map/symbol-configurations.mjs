// Host bindings for UIKit settings. Rust chooses which original font,
// color, weight and scale members survive the configuration operations.
import { FONT_RECIPES } from "./constructor-host.mts";
import { problemOf, typed, typeOf } from "./inputs.mts";
import { prepareValue } from "./observations.mts";

const isConfiguration = (arg) => typeOf(arg?.value) === "symbolConfiguration";

export function configuration(args, environment) {
  const { font, textStyle, self, other, paletteColors } = args;
  const styled = font ?? (textStyle && FONT_RECIPES.textStyle({ style: textStyle }, environment));
  if (problemOf(styled?.value)) return styled;
  const fields = prepareValue("symbol", {
    args, self: isConfiguration(self), other: isConfiguration(other),
    font: typeOf(styled?.value) === "font" ? styled.value : undefined,
  });
  if (!fields) return;
  const members = {};
  for (const [key, field] of Object.entries(fields)) {
    if (field.base) members[key] = args[field.base].value[field.member];
    else if (field.font) members[key] = styled.value[field.font];
    else if (field.source) members[key] = args[field.source];
    else if (field.palette !== undefined) members[key] = { value: paletteColors.value[field.palette] };
    else members[key] = field;
  }
  return typed("symbolConfiguration", members);
}
