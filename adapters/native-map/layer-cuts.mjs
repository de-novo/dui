// The cut that a Compose graphics layer makes when it paints into a picture of its own.
//
// Such a layer has only its box to paint into, so what its content paints outside is lost. The
// layer needs the picture for an opacity below 1, a blend mode, a color filter, a render effect
// and `CompositingStrategy.Offscreen`; `ModulateAlpha` fades each drawing step instead of the
// picture (`layerCuts` in fixtures/native-motion/samples.json). The shadow of the layer itself
// and the spread of its render effect are not cut.
const FUNCTIONS = /^Compose\/androidx\.compose\.ui\.(draw\.(AlphaKt\.alpha|BlurKt\.blur)|graphics\.GraphicsLayerModifierKt\.graphicsLayer)$/;
const SCOPE = /^Compose\/androidx\.compose\.ui\.graphics\.(GraphicsLayerScope|layer\.GraphicsLayer)\./;
const RADIUS = /^border(Top|Bottom)(Left|Right)Radius$/;
const isRound = (style) => style && RADIUS.test(style.property) && style.value.value !== 0;

const NONE = { value: 0, unit: "px" };
/** The box of the element as a clip of everything that it paints. */
export const BOX_CLIP = { kind: "clipShape", clips: [{ shape: { inset: { top: NONE, right: NONE, bottom: NONE, left: NONE } } }] };

/** The layer that a result belongs to: that of one modifier by its place, or that of a block,
 * whose moves and turns come as one `layerTransform`. */
export function layerOf({ input = "", index }) {
  if (FUNCTIONS.test(input)) return index;
  return SCOPE.test(input) || input === "layerTransform" ? "block" : undefined;
}

/** The calls of one element that make one layer: a modifier, or all the values of a block. */
export function layersOf(results) {
  const layers = new Map();
  for (const result of results) {
    const layer = layerOf(result);
    if (layer === undefined || !result.style) continue;
    layers.set(layer, [...(layers.get(layer) ?? []), result]);
  }
  return [...layers.values()];
}

/** Whether a layer with these values paints into a picture of its own. */
function hasPicture(values) {
  const { opacity, opacityCompositing, isolation, blendMode, filter } = values;
  const fades = opacity?.kind === "number" && opacity.value < 1 && opacityCompositing?.value !== "per-draw";
  return fades || isolation?.value === "isolate" || filter !== undefined || (blendMode !== undefined && blendMode.value !== "normal");
}

const spreads = ({ property, value }) => property === "elevation" || (property === "filter" && value.operations?.some(({ kind }) => kind === "blur"));

/** The results with the cut of each layer after the values of the layer. */
export function withLayerCuts(results) {
  const added = new Map();
  for (const layer of layersOf(results)) {
    const values = Object.fromEntries(layer.map(({ style }) => [style.property, style.value]));
    if (!hasPicture(values) || values.clipShape || values.overflowX) continue;
    const last = layer.at(-1);
    const write = (property, value) => ({ ...last, style: { ...last.style, property, value } });
    const clip = { kind: "keyword", value: "clip" };
    const outside = results.some((result) => result.style && result.index <= last.index && spreads(result.style));
    // A cut inside an effect follows the round corners of the box, but the layer's is a rectangle.
    const square = results.some(({ style }) => isRound(style)) ? [write("overflowClipRadius", { kind: "length", value: 0, unit: "px" })] : [];
    added.set(last, outside ? [write("overflowX", clip), write("overflowY", clip), ...square] : [write("clipShape", BOX_CLIP)]);
  }
  return results.flatMap((result) => [result, ...(added.get(result) ?? [])]);
}

const isFaded = ({ value } = {}) => value !== undefined && value.value < 1;
const look = (offset, isCut) => (isCut ? { offset, value: BOX_CLIP, composition: "intersect" } : { offset });
const isSame = (a, b) => a !== undefined && !a.value === !b.value;

/** The keyframes of the cut of a layer that fades by `keyframes`: it is there from one keyframe
 * to the next as long as one of them has an opacity below 1. A keyframe without a value has the
 * clip of the element alone, and two at one offset are a jump. */
function cutFrames(keyframes) {
  const starts = keyframes[0].offset > 0 ? [{ offset: 0 }] : [];
  const ends = keyframes.at(-1).offset < 1 ? [{ offset: 1 }] : [];
  const frames = [...starts, ...keyframes, ...ends];
  const looks = frames.slice(1).flatMap((frame, k) => [frames[k], frame].map(({ offset }) => look(offset, isFaded(frames[k]) || isFaded(frame))));
  const cut = [];
  for (const next of [...looks, look(1, isFaded(frames.at(-1)))]) {
    if (isSame(cut.at(-1), next) && (isSame(cut.at(-2), next) || cut.at(-1).offset === next.offset)) cut.pop();
    cut.push(next);
  }
  return cut;
}

/** The animations of one fact of a Compose element with the cut of its layer while it fades.
 * What it paints outside of its box comes back at once when the opacity is 1 (`fadeCuts`). */
export function withFadeCuts(platform, animations) {
  if (platform !== "Compose") return animations;
  const fadeOf = ({ part, tracks }) => (part ? undefined : tracks?.find(({ property }) => property === "opacity"));
  // The layer of a scaled shared element is as large as the changing box, which is not the box
  // of its content (`sharedCuts`).
  if (animations.some(({ geometry }) => geometry?.scaled))
    return animations.some(fadeOf) ? animations.map((one) => (one.geometry?.scaled ? { ...one, geometry: { ...one.geometry, clipsFading: true } } : one)) : animations;
  return animations.map((animation) => {
    const fade = fadeOf(animation);
    if (!fade) return animation;
    // Of two values that the application sets at least one is below 1.
    const keyframes = cutFrames(fade.keyframes ?? [{ offset: 0, value: { value: 0 } }, { offset: 1, value: { value: 1 } }]);
    return { ...animation, tracks: [...animation.tracks, { property: "clipShape", keyframes }] };
  });
}
