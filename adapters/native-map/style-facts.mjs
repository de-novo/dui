// Convert one resolved SDK fact at a time. The caller owns element identity,
// modifier order, resource resolution and source locations. Never evaluate text.
import registry from "../../rules/input/native.v1.json" with { type: "json" };

const rules = new Map();
for (const { input, property, kind } of registry.entries) {
  if (rules.has(input)) throw new Error("Duplicate style binding " + input);
  rules.set(input, { property, kind });
}

function convertValue(kind, value, unit) {
  // Only accept a resolved RGBA tuple. Raw platform strings and packed ARGB
  // integers have different byte orders and cannot be interpreted generically.
  if (kind === "rgba") {
    if (
      unit !== undefined ||
      !Array.isArray(value) ||
      value.length !== 4 ||
      !Array.from(value).every((n) => Number.isInteger(n) && n >= 0 && n <= 255)
    )
      return;
    return {
      kind: "color",
      value: "#" + value.map((n) => n.toString(16).padStart(2, "0")).join(""),
    };
  }
  if (!Number.isFinite(value)) return;
  switch (kind) {
    case "dp":
    case "signedDp":
      if (unit === "dp" && (kind === "signedDp" || value >= 0))
        return { kind: "length", value, unit };
      return;
    case "dimension":
    case "signedDimension":
      if (["dp", "px", "sp"].includes(unit) && (kind === "signedDimension" || value >= 0))
        return { kind: "length", value, unit };
      return;
    case "opacity":
      if (value < 0 || value > 1) return;
      break;
    case "positive":
      if (value <= 0) return;
      break;
    case "nonnegative":
      if (value < 0) return;
      break;
    default:
      throw new Error("Unknown conversion " + kind);
  }
  if (unit === undefined) return { kind: "number", value };
}

export function convertNativeStyle({ platform, path, value, unit, from }) {
  const rule = rules.get(platform + "/" + path);
  const converted = rule && convertValue(rule.kind, value, unit);
  if (!converted)
    return {
      unresolvedStyle: {
        ...from,
        reason: rule ? "Unresolved native style value or unit" : "Unmapped native style input",
      },
    };
  return { style: { property: rule.property, value: converted, from } };
}
