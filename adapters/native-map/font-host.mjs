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

// Preserve the host's primitive conversion of arrays. An invalid amount
// must not turn into JSON null, which the SDK compares as an explicit zero.
function observedTraits(args, attribute) {
  const field = attribute ? args.value : args.attributes?.value?.traits;
  if ((attribute && attribute !== "traits") || !field?.value) return args;
  let traits = field.value;
  for (const name of ["weight", "width"]) {
    const value = traits[name]?.value;
    if (Array.isArray(value) || (typeof value === "number" && !Number.isFinite(value))) {
      const amount = Number(value);
      traits = { ...traits, [name]: { ...traits[name], value: Number.isFinite(amount) ? amount : undefined } };
    }
  }
  if (traits === field.value) return args;
  const changed = { ...field, value: traits };
  if (attribute) return { ...args, value: changed };
  return { ...args, attributes: { ...args.attributes, value: { ...args.attributes.value, traits: changed } } };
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
      make, args: observedTraits(observe(args, refs), attribute), platform, tags, options: { set, attribute }, environment: { fonts, contentSize, displayScale },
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
