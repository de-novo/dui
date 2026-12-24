// The view or layer that masks another one (`UIView.mask`, `CALayer.mask`): what it paints
// shows, as opaque as it paints it, and all around it is hidden (measured with UIKit on Mac
// Catalyst 26.5). It lies in the space of the view that it masks. An outline or a box in one
// opaque color is a clip, and a gradient over the whole view a mask layer. Another view paints
// a picture that the model has no mask for.
import { onlyAlpha } from "./gradient-masks.mjs";
import { Missing } from "./missing-fact.mjs";
import { isColor } from "./native-shapes.mjs";
import { resolveValues } from "./native-values.mjs";
import { axisGradient } from "./style-facts.mjs";
import { pathOutline } from "./vector-outline.mjs";

const dp = (value) => ({ value, unit: "dp" });
const isOpaque = (color) => isColor(color) && color[3] === 255;
const SIDES = ["x", "y", "width", "height"];
const isRect = (rect) => SIDES.every((side) => Number.isFinite(rect?.[side]));

function rectOf(rect, what) {
  if (!isRect(rect)) throw new Missing(`The mask needs ${what}`);
  return rect;
}

const isWhole = (frame, { width, height }) => frame.x === 0 && frame.y === 0 && frame.width === width && frame.height === height;

const MASKS = {
  /** The filled outline of a shape layer. */
  shape({ path, frame = { x: 0, y: 0 }, fillColor = [0, 0, 0, 255], fillRule = "nonZero", ...more }) {
    if (Object.keys(more).length || !isOpaque(fillColor) || frame.x !== 0 || frame.y !== 0) throw new Missing("The mask paints more than the filled outline of its layer");
    const outline = pathOutline(path, undefined, {});
    if (outline?.kind !== "clipShape") throw new Missing("The path of the mask is not known");
    if (fillRule === "evenOdd") outline.clips[0].shape.path.fillRule = "evenodd";
    return { property: "clipShape", value: outline };
  },

  /** A gradient over the whole view. */
  gradient({ colors, locations = null, startPoint = { x: 0.5, y: 0 }, endPoint = { x: 0.5, y: 1 }, frame, type = "axial", ...more }, whole) {
    if (Object.keys(more).length || type !== "axial" || !isWhole(rectOf(frame, "its own frame"), whole())) throw new Missing("The mask is no straight gradient over the whole view");
    const gradient = onlyAlpha({ colors, stops: locations, begin: startPoint, end: endPoint });
    const value = gradient && axisGradient(gradient, "unit", { isMask: true });
    if (!value) throw new Missing("The gradient of the mask has no form in the model");
    return { property: "maskLayers", value };
  },

  /** A plain box in one color, which can have round corners. */
  box({ frame, backgroundColor = null, cornerRadius = 0, ...more }) {
    if (Object.keys(more).length || !isOpaque(backgroundColor)) throw new Missing("The mask paints more than a box in an opaque color");
    const rect = Object.fromEntries(SIDES.map((side) => [side, dp(rectOf(frame, "its own frame")[side])]));
    const corner = { x: dp(cornerRadius), y: dp(cornerRadius) };
    const round = cornerRadius ? { round: { topLeft: corner, topRight: corner, bottomRight: corner, bottomLeft: corner } } : {};
    return { property: "clipShape", value: { kind: "clipShape", clips: [{ shape: { xywh: { ...rect, ...round } } }] } };
  },
};

export const appleMaskRules = {
  layerMask({ rule, read, around, like }) {
    const { value, ...fact } = read.at(-1);
    if (value === null) return { gives: [] };
    if (fact.platform === "macOS" && fact.yAxis !== "down") throw new Missing("The y axis of the masked layer has to run down");
    const paints = MASKS[rule.types[value?.type]];
    if (!paints) throw new Missing("The mask is a view whose picture the model has no mask for");
    const members = Object.entries(value.arguments ?? {}).map(([name, item]) => [name, resolveValues([{ ...fact, value: item }])[0].value]);
    const whole = () => rectOf({ x: 0, y: 0, ...around(rule.size, "the size of the view") }, "the size of the view");
    return { gives: [like("model", undefined, { model: paints(Object.fromEntries(members), whole) })] };
  },
};
