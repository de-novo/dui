// A transition that begins or ends partway (`CATransition.startProgress` and `endProgress`).
import { isRecord } from "./motion-table.mjs";
import { transform } from "./motion-tracks.mjs";

/** The value of plain numbers and shares of two ends at a share of the way between them. */
function between(from, to, share) {
  if (typeof from === "number") return from + (to - from) * share;
  if (!isRecord(from)) return from;
  return Object.fromEntries(Object.entries(from).map(([name, value]) => [name, between(value, to[name], share)]));
}

/** The part of a transition between two shares of its way. */
export function partway(effect, start, end) {
  const rest = (property) => (property === "opacity" ? { kind: "number", value: 1 } : transform({ translate: { x: { value: 0, unit: "percent" }, y: { value: 0, unit: "percent" } } }));
  const cut = ({ keyframes, ...track }) => {
    const all = keyframes.map(({ offset, value = rest(track.property) }) => ({ offset, value: isRecord(value) ? percent(value) : value }));
    const at = (share) => {
      const next = Math.max(1, all.findIndex(({ offset }) => offset >= share));
      const [a, b] = [all[next - 1], all[next]];
      return { value: value(a.value, b.value, (share - a.offset) / (b.offset - a.offset)) };
    };
    const inner = all.filter(({ offset }) => offset > start && offset < end);
    const frames = [{ offset: 0, ...at(start) }, ...inner.map(({ offset, value: inside }) => ({ offset: (offset - start) / (end - start), value: inside })), { offset: 1, ...at(end) }];
    return { ...track, keyframes: track.part ? frames.map((frame) => ({ ...frame, composition: "accumulate" })) : frames };
  };
  const value = (a, b, share) => (a.operations ? { ...a, operations: a.operations.map((one, index) => between(one, b.operations[index], share)) } : between(a, b, share));
  return { ...effect, tracks: effect.tracks.map(cut) };
}

/** A length of nothing as a percentage, so that it mixes with others. */
function percent(value) {
  if (!value.operations) return value;
  const length = (one) => (one.value === 0 ? { value: 0, unit: "percent" } : one);
  return { ...value, operations: value.operations.map(({ translate }) => ({ translate: { x: length(translate.x), y: length(translate.y) } })) };
}
