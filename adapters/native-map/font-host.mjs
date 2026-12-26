// Only the host can identify resolved SDK objects. A record with exactly
// the same keys as a font, matrix or list of faces is not a substitute.
import { request } from "./constructor-host.mjs";
import { problem, typed, typeOf } from "./inputs.mts";

// Annotate only argument wrappers, never a caller's value. A retained
// wrapper can refer to a callback, a typed object or an explicit undefined.
// Decode its index against this call even when the reply came from cache.
const reference = "\0fontMember";
function observe(args, refs) {
  const member = (field) => ({ ...field, [reference]: refs.push(field) - 1 });
  return Object.fromEntries(Object.entries(args).map(([key, arg]) => {
    const observed = member(arg);
    if (typeOf(arg.value) === "font") {
      observed.value = Object.fromEntries(Object.entries(arg.value).map(([name, item]) => [name, member(item)]));
    }
    return [key, observed];
  }));
}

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
    const refs = [];
    const result = request("font", {
      make, args: observe(args, refs), platform, tags, options: { set, attribute }, environment: { fonts, contentSize, displayScale },
    });
    if (!result) return;
    if (result.reason) return problem(result.reason);
    if (result.absent) return { value: undefined };
    if (result.original) return { value: args.self.value };
    if (result.unit) return result;
    for (const [name, member] of Object.entries(result.value)) {
      if (Object.hasOwn(member, reference)) result.value[name] = refs[member[reference]];
    }
    return typed("font", result.value);
  };
}

const names = [
  "textStyle", "systemFont", "fontWith", "boldFont", "scaleFont", "descriptorFont", "namedFont",
  "fontTraits", "fontAttributes", "fontAttribute", "scaledFont", "scaledValue", "scaledMetric",
];
export const FONT_RECIPES = Object.fromEntries(names.map((name) => [name, font(name)]));
