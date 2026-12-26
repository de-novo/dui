// Only the host can identify resolved SDK objects. A record with exactly
// the same keys as a font, matrix or list of faces is not a substitute.
import { request } from "./constructor-host.mjs";
import { problem, typed, typeOf } from "./inputs.mts";

function font(make) {
  return (args, { platform, environment, set, attribute }) => {
    const { fonts, contentSize, displayScale } = environment;
    const fields = attribute ? { [attribute]: args.value } : args.attributes?.value;
    const list = fields?.cascadeList?.value;
    const tags = {
      self: typeOf(args.self?.value), descriptor: typeOf(args.descriptor?.value),
      font: typeOf(args.font?.value), matrix: typeOf(args.matrix?.value),
      attributeMatrix: typeOf(fields?.matrix?.value), cascade: Array.isArray(list) ? list.map(typeOf) : undefined,
    };
    const result = request("font", {
      make, args, platform, tags, options: { set, attribute }, environment: { fonts, contentSize, displayScale },
    });
    if (!result) return;
    if (result.reason) return problem(result.reason);
    if (result.original) return { value: args.self.value };
    if (result.unit) return result;
    return typed("font", result.value);
  };
}

const names = [
  "textStyle", "systemFont", "fontWith", "boldFont", "scaleFont", "descriptorFont", "namedFont",
  "fontTraits", "fontAttributes", "fontAttribute", "scaledFont", "scaledValue", "scaledMetric",
];
export const FONT_RECIPES = Object.fromEntries(names.map((name) => [name, font(name)]));
