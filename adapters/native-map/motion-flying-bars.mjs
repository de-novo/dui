// The navigation bars of two iOS screens while one comes over the other. The bars do not move with
// their screens: each part of both flies above them on its own way, and a title turns into the
// label of the back button. The ways are those of Flutter's public source.
import { curveOf, flipped } from "./motion-solvers.mts";
import { argumentsOf, gap, isRecord, own } from "./motion-table.mts";
import { curved } from "./motion-timing.mjs";
import { transform } from "./motion-tracks.mjs";

const number = (value) => ({ kind: "number", value });
const length = (value) => ({ kind: "length", value, unit: "px" });
const keyword = (value) => ({ kind: "keyword", value });
const moved = ([x, y]) => transform({ translate: { x: { value: x, unit: "px" }, y: { value: y, unit: "px" } } });
const scaled = (size) => transform({ scale: { x: size, y: size } });

/** What lies lower comes first. */
const ORDER = {
  below: ["background", "backChevron", "backLabel", "leading", "middle", "largeTitle", "trailing", "bottom"],
  above: ["background", "leading", "backChevron", "backLabel", "middle", "largeTitle", "trailing", "bottom"],
};

/** The properties of a text that the title takes from the label, with how the model writes them. */
const TEXT = { fontSize: length, fontWeight: number, letterSpacing: length, color: (value) => ({ kind: "color", value }), fontFamily: keyword };

/** A way of a value: from `from` to `to` in the part `over` of the flight, along `curve`. */
const way = (from, to, over = [0, 1], curve = { kind: "linear" }) => ({ from, to, over, curve });
const fadesOut = (end, curve) => ({ property: "opacity", as: number, ...way(1, 0, [0, end], curve) });
const fadesIn = (begin, curve) => ({ property: "opacity", as: number, ...way(0, 1, [begin, 1], curve) });
const moves = (from, to, over, curve) => ({ property: "transform", part: "translate", as: moved, ...way(from, to, over, curve) });
const HIDDEN = [{ property: "opacity", as: number, ...way(0, 0) }];

const place = (part, what) => (part && Array.isArray(part.box) && part.box.every(Number.isFinite) ? part.box : gap("The place of a part of the bar is not known", what));
const partOf = (bar, role) => own(bar.parts ?? {}, role);
/** A large title hides the small one, unless the application wrote one. */
const showsMiddle = (bar) => !!partOf(bar, "middle") && (!bar.large || bar.userMiddle === true);

/** How far the text of one bar goes to the text of the other: its leading edge and the middle of
 * its height until `arrives`, and the top of the text as long as its size changes. */
function between(from, to, arrives, { below, above, rtl }) {
  const start = ([x, , width], bar) => (rtl ? bar.width - x - width : x);
  const [one, other] = [place(from, "from"), place(to, "to")];
  const [, top, , high] = place({ box: from.textBox ?? one }, "from");
  const [, end, , low] = place({ box: to.textBox ?? other }, "to");
  const across = (rtl ? -1 : 1) * (start(other, above) - start(one, below));
  const shrinks = (high - low) / 2;
  const down = end - top - shrinks;
  return [[0, [0, 0]], ...(arrives < 1 ? [[arrives, [across, down + arrives * shrinks]]] : []), [1, [across, down + shrinks]]];
}

/** The text of one bar takes the look of a text of the other on the way. */
function restyled(from, to) {
  if (!isRecord(from) || !isRecord(to)) gap("The text style of a bar is not known");
  return Object.entries(TEXT).filter(([name]) => from[name] !== to[name]).map(([property, as]) => {
    if (from[property] === undefined || to[property] === undefined) gap("The text style of a bar is not known", property);
    return { property, as, ...way(from[property], to[property]) };
  });
}

const TITLES = { middle: "title", largeTitle: "largeTitle" };

/** A title on its way to the label of the back button. The label itself goes the same way, from
 * the place and the look of the title. */
function turned(title, context, fade, { isLabel = false } = {}) {
  const { below, above, forwards } = context;
  const stops = between(partOf(below, title), partOf(above, "backLabel"), title === "largeTitle" && forwards ? 0.7 : 1, context);
  const [, whole] = stops.at(-1);
  const seen = isLabel ? stops.map(([at, by]) => [at, by.map((value, axis) => value - whole[axis])]) : stops;
  return { tracks: [{ ...moves(), stops: seen }, fade, ...restyled(below.styles?.[TITLES[title]], above.styles?.back)], turns: true };
}

/** The ways of the parts, by the bar and the part. `slide` is the way of the screens and `far` the
 * width of the bar toward the end of the line. */
const WAYS = {
  below: {
    background: ({ below, far, slide }) => ({ clock: "screen", tracks: [moves([0, 0], [-far(below), 0], [0, 1], slide)] }),
    leading: ({ ease }) => ({ tracks: [fadesOut(0.4, ease.out)] }),
    backChevron: ({ ease }) => ({ tracks: [fadesOut(0.6, ease.out)] }),
    trailing: ({ ease }) => ({ tracks: [fadesOut(0.6, ease.out)] }),
    backLabel: ({ below, far, ease }) => ({ tracks: [moves([0, 0], [-far(below) / 2, 0]), fadesOut(0.2, ease.out)] }),
    middle(context) {
      const { below, above, ease } = context;
      const fade = fadesOut(below.userMiddle ? 0.4 : 0.7, ease.out);
      if (!showsMiddle(below)) return { tracks: HIDDEN };
      if (partOf(above, "backLabel")) return turned("middle", context, fade);
      return { tracks: partOf(above, "leading") ? [fade] : HIDDEN };
    },
    largeTitle(context) {
      const { below, above, far, ease } = context;
      if (!below.large) return { tracks: HIDDEN };
      if (partOf(above, "backLabel")) return turned("largeTitle", context, fadesOut(0.6, ease.out));
      return { tracks: [moves([0, 0], [far(below) / 4, 0]), fadesOut(0.4, ease.out)] };
    },
    bottom: ({ below, far, searchable, header }) => ({ tracks: [moves([0, 0], [-far(below), 0], [0, 1], header.below), ...(searchable ? [] : [fadesOut(0.8, header.below)])] }),
  },
  above: {
    background: ({ above, far, slide }) => ({ clock: "screen", tracks: [moves([far(above), 0], [0, 0], [0, 1], slide)] }),
    leading: ({ ease }) => ({ tracks: [fadesIn(0.6, ease.in)] }),
    trailing: ({ ease }) => ({ tracks: [fadesIn(0.4, ease.in)] }),
    // The first arrow of a stack grows as it comes, and goes sooner than the others.
    backChevron({ below, above, forwards, side }) {
      const first = !partOf(below, "backChevron");
      const from = first ? side * 2 * place(partOf(above, "backChevron"), "backChevron")[2] : 0;
      const grows = { property: "transform", part: "scale", as: scaled, ...way(0, 1, forwards ? [0, 0.2] : [0.8, 1]) };
      return { clock: "screen", tracks: [moves([from, 0], [0, 0], forwards ? [0, 0.5] : [0.5, 1]), ...(first ? [grows] : []), fadesIn(first && !forwards ? 0.9 : 0.4)] };
    },
    backLabel(context) {
      const { below, ease } = context;
      if (below.large) return turned("largeTitle", context, fadesIn(0.4, ease.in), { isLabel: true });
      return partOf(below, "middle") ? turned("middle", context, fadesIn(0.3, ease.in), { isLabel: true }) : { tracks: HIDDEN };
    },
    // Its middle starts at the edge of the screen.
    middle({ above, rtl, side, ease }) {
      if (!showsMiddle(above)) return { tracks: HIDDEN };
      const [x, , width] = place(partOf(above, "middle"), "middle");
      const start = rtl ? above.width - x - width : x;
      return { tracks: [moves([side * (above.width - width / 2 - start), 0], [0, 0]), fadesIn(0.25, ease.in)] };
    },
    largeTitle: ({ above, far, header }) => ({ tracks: above.large ? [moves([far(above), 0], [0, 0], [0, 1], header.above), fadesIn(0, header.above)] : HIDDEN }),
    bottom: ({ above, far, searchable, header }) => ({ tracks: [moves([far(above), 0], [0, 0], [0, 1], header.above), ...(searchable ? [] : [fadesIn(0, header.above)])] }),
  },
};

const eased = (easing) => (curved(easing) ? { easing } : {});

/** The keyframes of a way, or of the way back. A way with `stops` goes straight between them. */
function keyframes({ from, to, over: [begin, end], curve, as, stops }, forwards) {
  if (stops) return (forwards ? stops : stops.map(([offset, value]) => [1 - offset, value]).reverse()).map(([offset, value]) => ({ offset, value: as(value) }));
  const [first, last, start, stop, easing] = forwards ? [from, to, begin, end, curve] : [to, from, 1 - end, 1 - begin, flipped(curve)];
  const at = (offset, value, more) => ({ offset, value: as(value), ...more });
  return [...(start > 0 ? [at(0, first)] : []), at(start, first, eased(easing)), at(stop, last), ...(stop < 1 ? [at(1, last)] : [])];
}

const held = (property, value) => ({ property, keyframes: [0, 1].map((offset) => ({ offset, value })) });

/** A bar whose border the flight draws has that of the bar above. */
const borderOf = ({ below, above }) => (below.border === above.border ? [] : [held("borderBottomColor", { kind: "color", value: above.border ?? "#00000000" })]);

/** The animations of one part of a bar, which the fact names by its `role`. `side` says whether
 * its screen lies `below` or `above` the other one, and `bars` gives both. */
export function flyingBarMotion(platform, rule, given, { role, side, bars }, rtl) {
  const values = argumentsOf(rule, given);
  if (values[rule.flies] !== true) return [];
  const { below, above } = bars ?? {};
  if (![below?.width, above?.width].every(Number.isFinite)) gap("The two navigation bars are not known");
  const wayOf = own(own(WAYS, side) ?? {}, role) ?? gap("The part of the bar is not known", [side, role].join(" "));
  if (role === "background" && bars[side].background === false) return [];
  const curve = (name) => curveOf(platform, rule.curves[name]);
  return ["enter", "exit"].map((phase) => {
    const forwards = (phase === "enter") === (side === "above");
    // These curves run the same way in both directions.
    const same = (name) => (forwards ? curve(name) : flipped(curve(name)));
    const direction = rtl ? -1 : 1;
    const context = {
      below, above, rtl, forwards, side: direction,
      far: (bar) => direction * bar.width,
      searchable: below.searchable === true && above.searchable === true,
      slide: same("screen"),
      header: { below: same("headerBelow"), above: same("headerAbove") },
      ease: { in: curve("in"), out: curve("out") },
    };
    const { clock, tracks, turns } = wayOf(context);
    const all = tracks.map(({ property, part, ...track }) => ({ property, ...(part ? { part } : {}), keyframes: keyframes(track, forwards).map((frame) => (part ? { ...frame, composition: "accumulate" } : frame)) }));
    if (role === "background") all.push(...borderOf(bars));
    if (turns) all.push(held("whiteSpace", keyword("nowrap")));
    const order = ORDER[side].indexOf(role) + (side === "above" ? ORDER.below.length : 0);
    all.push(held("topLayer", keyword("painted")), held("zIndex", number(order)));
    return {
      trigger: { kind: "presence", phase },
      timing: { durationMs: values[rule.duration], ...(clock === "screen" ? {} : eased(curve("flight"))) },
      tracks: all,
      // The text changes its size, and the place it has in the bar does not.
      ...(turns ? { geometry: { changes: "both", holds: true } } : {}),
    };
  });
}
