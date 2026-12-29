import { COVERING } from "./motion-solvers.mts";
import { isNode, isRecord, prepare, motion } from "./motion-table.mts";

type Data = Record<string, any>;

// The running timing may hold application callbacks. Preserve its handles.
export function raised(timing: Data, order = 0) {
  const { fill: _fill, ...running } = timing;
  return {
    trigger: { kind: "change" },
    timing: running,
    tracks: prepare("raised", { order: order || undefined }),
  };
}

export function overlayCut(cut: Data | string, rtl: boolean, cutBy: unknown) {
  const node = isNode(cut);
  const clip = node ? (cut as Data).arguments?.clipShape : cut;
  const plan = prepare("overlayCut", {
    node,
    shape: String(clip?.shape ?? clip),
    rtl: !!rtl,
    corners: clip?.corners,
  });
  return plan === "parent" ? (cutBy ? { clipWithin: cutBy } : {}) : plan;
}

// Cache only the two selectors. Neither requested endpoints nor arguments
// with application-owned objects are retained.
const selectors = new Map<string, string | { option: string }>();
function selection(platform: string, input: string, type: string) {
  const key = JSON.stringify([platform, input, type]);
  const hit = selectors.get(key);
  if (hit !== undefined) return hit;
  const result = prepare("takeover", { platform, input, type });
  if (selectors.size >= 128) selectors.clear();
  if (key.length <= 512) selectors.set(key, result);
  return result;
}

export function takenOver({ platform, input, values, spec }: Data) {
  if (values?.shown === undefined) return { values };
  const { from, to, shown } = values;
  const source = selection(platform, input, spec.type);
  if (source === "shown") return { values: { from: shown, to } };
  if (source === "additive") return { values: { from: from - to, to: 0 }, additive: true };
  const option = spec.arguments?.[source.option];
  const options = (Array.isArray(option) ? option : [option]).map((o) =>
    o === true ? true : String(o),
  );
  return { values: { from: prepare("current", options) ? shown : from, to } };
}

export const extentOf = (sizes: Data | undefined, name: string, axis: string) =>
  prepare("extent", { name, axis, width: sizes?.[name]?.width, height: sizes?.[name]?.height });

export function throughContainer(
  { towards, align, share }: Data,
  values: Data,
  phase: string,
  { rtl, sizes, alignment }: Data,
) {
  const point = values[align] ?? alignment ?? "TopStart";
  return prepare("slide", {
    side: String(values[towards]),
    rtl: !!rtl,
    key: share,
    share: values[share],
    enter: phase === "enter",
    alignment: isRecord(point) || Array.isArray(point) ? point : String(point),
    sizes: { containerBefore: sizes?.containerBefore, container: sizes?.container },
  });
}

export function toContainerEdge({ edge }: Data, values: Data, { rtl }: Data) {
  return prepare("slide", { side: String(values[edge]), rtl: !!rtl });
}

// Keep the sampled numbers separate from mutable effect objects. JSON
// round-tripping the samples would lose the sign of zero.
type Turn = { template: Data; samples: [number, number, number][]; effects: Data[] };
const turns = new Map<string, Turn>();
export function flipEffects(rule: Data, phase: string, size?: Data) {
  const { flip, distance, late, shade } = rule;
  const request = {
    flip,
    distance,
    late: late ?? 0,
    shade,
    enter: phase === "enter",
    width: size?.width,
    height: size?.height,
  };
  const key = JSON.stringify(request);
  let plan = turns.get(key);
  if (!plan) {
    const { template, effects } = motion({ solve: "flip" }, request);
    const samples = effects[0].tracks[0].keyframes;
    effects[0].tracks[0].keyframes = [];

    plan = { template, samples, effects };
    if (turns.size >= 128) turns.clear();
    if (key.length <= 512) turns.set(key, plan);
  }
  const { template, samples } = plan;
  const [{ rotate3d }, { translate }, { perspective }] = template.value.operations;
  const [turn, veil] = plan.effects;
  const [movement, opacity] = turn.tracks;
  const { x, y, z } = rotate3d;
  const unit = translate.z.unit;
  const keyframes = samples.map(([offset, degrees, depth]) => ({
    offset,
    value: {
      kind: template.value.kind,
      operations: [
        { rotate3d: { x, y, z, degrees } },
        {
          translate: {
            x: { value: translate.x.value, unit },
            y: { value: translate.y.value, unit },
            z: { value: depth, unit },
          },
        },
        { perspective: { distance: { value: perspective.distance.value, unit } } },
      ],
    },
    composition: template.composition,
  }));
  const tracks = [{ ...movement, keyframes }, copyTrack(opacity)];
  const result: Data[] = [{ tracks }];
  if (veil)
    result.push({ part: { ...veil.part, style: COVERING }, tracks: [copyTrack(veil.tracks[0])] });
  return result;
}

function copyTrack(track: Data) {
  return {
    ...track,
    keyframes: track.keyframes.map((frame: Data) => {
      const copy: Data = { ...frame, value: { ...frame.value } };
      if (frame.easing) copy.easing = { ...frame.easing };
      return copy;
    }),
  };
}
