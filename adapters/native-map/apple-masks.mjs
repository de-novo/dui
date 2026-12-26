// The view or layer that masks another one (`UIView.mask`, `CALayer.mask`): what it paints
// shows, as opaque as it paints it, and all around it is hidden (measured with UIKit on Mac
// Catalyst 26.5). It lies in the space of the view that it masks. An outline or a box in one
// opaque color is a clip, and a gradient over the whole view a mask layer. Another view paints
// a picture that the model has no mask for.
import { Missing } from "./missing-fact.mjs";
import { plan } from "./appearance.mjs";
import { resolveValues } from "./native-values.mjs";
import { axisGradient } from "./style-facts.mjs";
import { pathOutline } from "./drawing.mts";

export const appleMaskRules = {
  layerMask(context) {
    const { read, like } = context;
    const { value, ...fact } = read.at(-1);
    const input = { reset: value === null, type: value?.type, platform: fact.platform, yAxis: fact.yAxis };
    const start = plan("mask", input, context);
    if (start.empty) return { gives: [] };
    const members = Object.fromEntries(Object.entries(value.arguments ?? {}).map(([name, item]) =>
      [name, resolveValues([{ ...fact, value: item }])[0].value]));
    const out = plan("mask", { ...input, members }, context);
    let model = out.model;
    if (out.shape) {
      const outline = pathOutline(members.path, undefined, {});
      if (outline?.kind !== "clipShape") throw new Missing("The path of the mask is not known");
      if (out.evenOdd) outline.clips[0].shape.path.fillRule = "evenodd";
      model = { property: "clipShape", value: outline };
    } else if (out.gradient) {
      const gradient = axisGradient(out.gradient, "unit", { isMask: true });
      if (!gradient) throw new Missing("The gradient of the mask has no form in the model");
      model = { property: "maskLayers", value: gradient };
    }
    return { gives: [like("model", undefined, { model })] };
  },
};
