// The effect over the screen below one that zooms (`ZoomOptions.dimmingVisualEffect`): it blurs
// and saturates what is behind it and lays a color over that, each as far as the way has gone.
import { faded } from "./motion-colors.mjs";
import { gap, isNode, own } from "./motion-table.mjs";
import { COVERING } from "./motion-veils.mjs";

/** The blur, the saturation and the color of an effect. Some styles follow the color scheme. */
function lookOf({ styles, unmeasured }, effect, { colorScheme }) {
  if (!isNode(effect) || effect.type !== "UIBlurEffect")
    gap("The effect is not known", effect?.type);
  const name = String(effect.arguments?.style).replace(/^.*\./, "");
  if (unmeasured.includes(name)) gap("dimmingMaterial", name);
  const look = own(styles, name) ?? gap("The effect is not known", name);
  return look.light
    ? own(look, colorScheme ?? gap("The effect depends on the environment: colorScheme"))
    : look;
}

/** The node of the effect, or none without one. `framed` gives a keyframe for each moment. */
export function dimmingPart(rule, effect, context, { framed, shareOf }) {
  if (!effect) return [];
  const { blur, saturate, color } = lookOf(rule, effect, context);
  const behind = (share) => ({
    kind: "filters",
    operations: [
      { kind: "blur", radius: { value: blur * share, unit: "px" } },
      { kind: "saturate", amount: 1 + (saturate - 1) * share },
    ],
  });
  const tracks = [
    ["backdropBlur", behind],
    ["background", (share) => ({ kind: "color", value: faded(color, share, "background") })],
  ];
  const gone = (value) => ({ offset: 1, value: value(0) });
  return [
    {
      part: { id: "zoom-effect", place: "before", style: COVERING },
      tracks: tracks.map(([property, value]) => ({
        property,
        keyframes: [...framed((moment) => value(shareOf(moment))), gone(value)],
      })),
    },
  ];
}
