// What several modifiers of one SwiftUI view draw together.
//
// Each modifier wraps the view before it. One element's declarations have a fixed order
// instead: background and outline, then clip, filters, opacity and transform. This module
// joins modifiers that the fixed order can express and leaves the others unresolved, with
// the reason, because they need a wrapper node.
import { definingInput } from "./native-inputs.mjs";
import { ruleFor } from "./style-facts.mjs";

const inner = (result) => ruleFor(result.input ?? "")?.modifier === "inner-first";
const PAINTS = new Set(["background", "fillLayers", "outlineStyle", "surfaceMaterial"]);
/** What a modifier does to the picture of the view before it. */
export const EFFECTS = new Set(["opacity", "filter", "transform", "clipShape", "maskLayers", "blendMode", "visibility"]);
const dropsShadow = (value) => value.operations?.some((o) => o.kind === "dropShadow");
const hasLength = (value) => value.operations?.some((o) => ["dropShadow", "blur"].includes(o.kind));
// Every SwiftUI modifier draws a flat picture, so what one turned in depth is flat again for
// the next one that does. A depth of exactly zero would make the matrix singular, and CSS
// draws nothing for that.
const FLAT = { scale: { x: 1, y: 1, z: 1e-6 } };
const turnsInDepth = (operation) => operation.rotate3d !== undefined;
const joined = (list) =>
  list.reduce((before, result) => {
    const { operations } = result.style.value;
    const flat = before.some(turnsInDepth) && operations.some(turnsInDepth);
    return [...before, ...(flat ? [FLAT] : []), ...operations];
  }, []);
// `ShapeStyle.blendMode` of the fill of a shape is the blend of the shape, measured on macOS
// 26.5. Of a background it leaves the content on top as it is.
const blendsPaint = (result) => result.input?.endsWith("SwiftUICore.ShapeStyle.blendMode(_:)");
const onlyMoves = (value) => value.operations?.every((o) => o.translate);

const PAINTED_OUTSIDE = "A later modifier paints outside this effect, which needs a wrapper node";
const PAINT_ALONE = "It blends the paint of the background and not what lies on it, which needs a wrapper node";
const TURNED = "Its lengths follow an earlier rotation or scale, which needs a wrapper node";
const FADED = "Its shadow falls from an already transparent view, which needs a wrapper node";
const CLIPPED = "Its shadow falls from an already clipped view, which needs a wrapper node";

// The corner radius of a rounded clip of the whole box, which clips the same way as a
// rounded border with hidden overflow. Only that form lets a filter draw outside the clip.
function roundedBox(value) {
  if (value.kind !== "clipShape" || value.clips?.length !== 1) return;
  const inset = value.clips[0].shape?.inset;
  if (!inset || value.clips[0].referenceBox) return;
  if (["top", "right", "bottom", "left"].some((side) => inset[side].value !== 0)) return;
  if (!inset.round) return {};
  const corners = ["topLeft", "topRight", "bottomRight", "bottomLeft"].map((name) => inset.round[name]);
  if (corners.some(({ x, y }) => x.value !== corners[0].x.value || y.value !== corners[0].x.value || x.unit !== y.unit)) return;
  return corners[0].x;
}

// Which modifier decides a trait of the font, the strongest first, measured with
// `ImageRenderer` on macOS 26.5: a trait modifier changes the font whatever their order, and
// of two equal modifiers the one nearer to the text wins.
const TRAITS = {
  fontWeight: ["fontWeight(_:)", "bold(_:)", "font(_:)"],
  fontVariationAxes: ["fontWidth(_:)", "font(_:)"],
  fontStyle: ["italic(_:)", "font(_:)"],
  fontFamily: ["monospaced(_:)", "font(_:)"],
};
const strength = (order, result) =>
  order.indexOf(definingInput(result.input).replace(/^.*?\/SwiftUICore\.View\./, ""));

const unresolved = (result, reason) => ({
  unresolvedStyle: { ...result.style.from, reason },
  index: result.index,
  input: result.input,
  properties: [result.style.property],
});

export function composeModifiers(results) {
  const modifiers = results.filter((r) => r.style && inner(r));
  if (!modifiers.length) return results;
  const of = (property) => modifiers.filter((r) => r.style.property === property);
  const replaced = new Map();
  const replace = (result, ...items) => replaced.set(result, items);

  for (const [property, order] of Object.entries(TRAITS)) {
    // `italic(false)` leaves an italic font as it is.
    const plain = (r) => property === "fontStyle" && r.style.value.value === "normal" && strength(order, r) === 0;
    const list = of(property);
    if (list.length < 2 || list.some((r) => strength(order, r) < 0)) continue;
    const ranked = list.toSorted((a, b) => plain(a) - plain(b) || strength(order, a) - strength(order, b) || a.index - b.index);
    for (const result of ranked.slice(1)) replace(result);
  }
  // A shadow falls outside a clip that comes before it.
  const shadows = of("filter").filter((r) => dropsShadow(r.style.value));
  for (const shadow of shadows) {
    if (of("maskLayers").some((mask) => mask.index < shadow.index)) replace(shadow, unresolved(shadow, CLIPPED));
    for (const clip of of("clipShape").filter((r) => r.index < shadow.index && !replaced.has(r))) {
      const radius = roundedBox(clip.style.value);
      if (!radius) {
        replace(shadow, unresolved(shadow, CLIPPED));
        continue;
      }
      const write = (property, value) => ({ ...clip, style: { ...clip.style, property, value } });
      replace(
        clip,
        ...(radius.unit ? [write("borderRadius", { kind: "length", ...radius })] : []),
        write("overflowX", { kind: "keyword", value: "clip" }),
        write("overflowY", { kind: "keyword", value: "clip" }),
      );
    }
  }
  for (const result of modifiers) {
    if (replaced.has(result) || !EFFECTS.has(result.style.property)) continue;
    const { value } = result.style;
    if (modifiers.some((r) => r.index > result.index && PAINTS.has(r.style.property)))
      replace(result, unresolved(result, PAINTED_OUTSIDE));
    else if (blendsPaint(result) && modifiers.some((r) => PAINTS.has(r.style.property)))
      replace(result, unresolved(result, PAINT_ALONE));
    else if (result.style.property === "filter") {
      const before = (property) => of(property).filter((r) => r.index < result.index);
      if (hasLength(value) && before("transform").some((r) => !onlyMoves(r.style.value)))
        replace(result, unresolved(result, TURNED));
      else if (dropsShadow(value) && before("opacity").length) replace(result, unresolved(result, FADED));
    }
  }
  // Filters and transforms apply in modifier order. They join only when nothing else comes
  // between the calls.
  for (const property of ["filter", "transform"]) {
    const list = of(property);
    if (list.length < 2 || list.some((r) => replaced.has(r))) continue;
    if (list.some((r, k) => k && r.index !== list[k - 1].index + 1)) continue;
    const last = list.at(-1);
    const value = { ...last.style.value, operations: joined(list) };
    for (const result of list) replace(result);
    replace(last, { ...last, style: { ...last.style, value } });
  }
  // `opacity` fades each drawing of a view by itself, and a view that is a group before that as
  // one picture (`compositingGroup()`, measured with `ImageRenderer` on macOS 26.5).
  const faded = of("opacityCompositing");
  const isGroup = ({ style }) => style.value.value === "group";
  const [groups, fades] = [faded.filter(isGroup), faded.filter((r) => !isGroup(r))];
  for (const fade of fades) if (groups.some((group) => group.index < fade.index)) replace(fade);
  for (const group of groups) if (!fades.some((fade) => group.index < fade.index)) replace(group);
  // An underline and a strikethrough draw together.
  const lines = of("textDecorationLine");
  if (lines.length > 1 && new Set(lines.map((r) => r.input)).size === lines.length) {
    const words = ["underline", "line-through"].filter((word) => lines.some((r) => r.style.value.value === word));
    const last = lines.at(-1);
    for (const result of lines) replace(result);
    replace(last, { ...last, style: { ...last.style, value: { kind: "keyword", value: words.join(" ") || "none" } } });
  }
  return results.flatMap((result) => replaced.get(result) ?? [result]);
}
