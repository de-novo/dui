// Convert one element's resolved SDK facts. The caller owns element identity,
// modifier order, resource resolution and source locations. Never evaluate text.
import registry from "../../rules/input/native.v1.json" with { type: "json" };

const rules = new Map();
for (const { input, property, kind, part, values } of registry.entries) {
  if (rules.has(input)) throw new Error("Duplicate style binding " + input);
  rules.set(input, { property, kind, part, values });
}

function hasOnly(record, keys) {
  return (
    record !== null &&
    typeof record === "object" &&
    !Array.isArray(record) &&
    Object.keys(record).every((key) => keys.includes(key))
  );
}

function shadowLayer(x, y, blur, unit, color, currentColor = false) {
  if (![x, y, blur].every(Number.isFinite) || blur < 0) return;
  const layer = { x: { value: x, unit }, y: { value: y, unit }, blur: { value: blur, unit } };
  if (!currentColor) {
    const rgba = convertValue("rgba", color);
    if (!rgba) return;
    layer.color = rgba.value;
  }
  return layer;
}

// Facts supply resolved SDK data. Preserve the whole layer stack or reject
// the declaration, including shadow variants with unknown paint semantics.
function textShadows(kind, value, unit) {
  if (unit !== (kind === "flutterShadows" || kind === "attributedShadow" ? "dp" : "px")) return;
  const stack = kind === "composeShadow" || kind === "attributedShadow" ? [value] : value;
  if (!Array.isArray(stack) || stack.length > 32) return;
  const layers = [];
  for (const shadow of stack) {
    let x, y, blur, color;
    if (kind === "cssShadows") {
      if (!hasOnly(shadow, ["x", "y", "blur", "color"])) return;
      ({ x, y, blur, color } = shadow);
    } else if (kind === "composeShadow") {
      if (
        !hasOnly(shadow, ["offset", "blurRadius", "color"]) ||
        !hasOnly(shadow.offset, ["x", "y"])
      )
        return;
      ({ x, y } = shadow.offset);
      blur = shadow.blurRadius;
      color = shadow.color;
    } else if (kind === "attributedShadow") {
      if (
        !hasOnly(shadow, ["shadowOffset", "shadowBlurRadius", "shadowColor"]) ||
        !hasOnly(shadow.shadowOffset, ["width", "height"])
      )
        return;
      ({ width: x, height: y } = shadow.shadowOffset);
      blur = shadow.shadowBlurRadius;
      color = shadow.shadowColor;
    } else {
      if (
        !hasOnly(shadow, ["offset", "blurSigma", "color"]) ||
        !hasOnly(shadow.offset, ["dx", "dy"]) ||
        !Number.isFinite(shadow.blurSigma)
      )
        return;
      ({ dx: x, dy: y } = shadow.offset);
      color = shadow.color;
      // The SDK exposes the Gaussian sigma. The model stores twice sigma.
      blur = shadow.blurSigma * 2;
    }
    const layer = shadowLayer(
      x,
      y,
      blur,
      unit,
      color,
      kind === "cssShadows" && !Object.hasOwn(shadow, "color"),
    );
    if (!layer) return;
    layers.push(layer);
  }
  // CSS lists the front layer first. Flutter facts arrive in paint order.
  if (kind === "cssShadows") layers.reverse();
  return { kind: "textShadows", layers };
}

function convertValue(kind, value, unit, values) {
  if (["composeShadow", "flutterShadows", "cssShadows", "attributedShadow"].includes(kind))
    return textShadows(kind, value, unit);
  // A closed set of platform constants or a switch. The entry lists what each one means.
  if (kind === "keyword") {
    const known = ["string", "boolean"].includes(typeof value) && Object.hasOwn(values, value);
    return unit === undefined && known ? { kind, value: values[value] } : undefined;
  }
  // Alternating dash and gap lengths. A list of zeros has no repeatable pattern.
  if (kind === "dashes") {
    if (value === null || (Array.isArray(value) && value.length === 0))
      return { kind: "keyword", value: "none" };
    if (
      unit !== "dp" ||
      !Array.isArray(value) ||
      !Array.from(value).every((n) => Number.isFinite(n) && n >= 0) ||
      !value.some((n) => n > 0)
    )
      return;
    return { kind: "dashPattern", dashes: value.map((n) => ({ value: n, unit })) };
  }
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
    // Zero is a hairline or a platform default here, not an absent stroke.
    case "positiveDp":
      return unit === "dp" && value > 0 ? { kind: "length", value, unit } : undefined;
    // Vector drawing coordinates. The model writes user units of a drawing as px.
    case "userUnits":
      if (unit === undefined && value >= 0) return { kind: "length", value, unit: "px" };
      return;
    case "dimension":
    case "signedDimension":
      if (["dp", "px", "sp"].includes(unit) && (kind === "signedDimension" || value >= 0))
        return { kind: "length", value, unit };
      return;
    case "number":
      break;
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
  const converted = rule && !rule.part && convertValue(rule.kind, value, unit, rule.values);
  if (!converted)
    return {
      unresolvedStyle: {
        ...from,
        reason: rule ? "Unresolved native style value or unit" : "Unmapped native style input",
      },
    };
  return { style: { property: rule.property, value: converted, from } };
}

function groupedShadow(entries, sourceForGroup) {
  const { kind, property } = entries[0].rule;
  const android = kind === "androidShadow";
  const unit = android ? "px" : "dp";
  const fields = new Map();
  for (const {
    fact,
    rule: { part },
  } of entries) {
    if (fields.has(part) || fact.unit !== (part === "color" ? undefined : unit)) return;
    fields.set(part, fact.value);
  }
  const from = sourceForGroup
    ? sourceForGroup(entries.map(({ fact }) => fact.from))
    : entries[0].fact.from;
  if (!from) return;
  const result = (layers) => ({
    style: { property, from, value: { kind: "textShadows", layers } },
  });
  // An explicitly nil UILabel ink clears the shadow regardless of offset.
  const label = kind === "labelShadow";
  if (label && fields.get("color") === null) return result([]);
  let x = fields.get("x"),
    y = fields.get("y");
  if (!android) {
    const offset = fields.get("offset");
    if (!hasOnly(offset, ["width", "height"])) return;
    ({ width: x, height: y } = offset);
  }
  const layer = shadowLayer(x, y, label ? 0 : fields.get("blur"), unit, fields.get("color"));
  if (!layer) return;
  // TextView removes the shadow when the radius is zero.
  return result(android && layer.blur.value === 0 ? [] : [layer]);
}

export function convertNativeStyles(facts, sourceForGroup) {
  const groups = new Map();
  const results = facts.map((fact, index) => {
    const rule = rules.get(fact.platform + "/" + fact.path);
    if (!rule?.part) return convertNativeStyle(fact);
    // Combine resolved parts only within one declaration. A syntax adapter
    // that holds the source bytes can join attribute spans for one element.
    const {
      syntax,
      text,
      location: { file, line, column, start, end },
    } = fact.from;
    const key = sourceForGroup
      ? rule.kind
      : JSON.stringify([rule.kind, syntax, text, file, line, column, start, end]);
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key).push({ fact, index, rule });
  });
  for (const entries of groups.values()) {
    const result = groupedShadow(entries, sourceForGroup);
    if (result) {
      results[entries.at(-1).index] = result;
    } else {
      for (const { fact, index } of entries) {
        results[index] = {
          unresolvedStyle: {
            ...fact.from,
            reason: "Incomplete, ambiguous or invalid native text shadow",
          },
        };
      }
    }
  }
  return results.filter(Boolean);
}
