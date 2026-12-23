// Sliders and progress, whose shapes are the newer ones that `compose` draws too.
import { agrees, amount, clone, part, rule } from "./shared.mjs";

/// The middle of the handle stands this far from the ends of the view at 0 and at 100%, and the
/// track goes on for the size of its corner.
const [SIDE, CORNER] = [22, 8];
/// The room between the middle of a handle and the track on each side of it.
const GAP = 6;

/// The rail of `compose` without steps, on the library's measures.
function rail(compose, facts, id, handles) {
  const { root, ...entry } = clone(compose);
  const own = root.parts.find(
    (one) => one.name === "rail" && one.only.includes("is:steps=0"),
  );
  const [first] = facts.probe(id, "row").filter(([start]) => start >= 14);
  agrees(SIDE - CORNER, first[0], "the start of the track");
  own.style = { ...own.style, left: SIDE, right: SIDE };
  for (const one of handles)
    (part(own, one).when ??= []).unshift(
      rule(["disabled"], { background: "$sliderDisabledHandle" }),
    );
  return { entry, root, own };
}

/// The marks at the ends of the track are in the color of what stands on it.
const stop = (one, side) => ({
  ...one,
  style: {
    ...one.style,
    [side]: 6 - CORNER,
    background: "$onSecondaryContainer",
  },
  when: [rule(["disabled"], { background: "$onSurface" })],
});

export function slider({ compose, facts }) {
  const { entry, root, own } = rail(compose.slider, facts, "slider", [
    "handle",
  ]);
  Object.assign(part(own, "active").style, {
    left: -CORNER,
    right: amount("rest", GAP),
  });
  Object.assign(part(own, "inactive").style, {
    left: amount("value", GAP),
    right: -CORNER,
  });
  own.parts = own.parts.map((one) =>
    one.name === "stop" ? stop(one, "right") : one,
  );
  return { ...entry, root };
}

export function rangeSlider({ compose, facts }) {
  const { entry, root, own } = rail(
    compose["range-slider"],
    facts,
    "range-slider",
    ["start-handle", "end-handle"],
  );
  Object.assign(part(own, "before").style, {
    left: -CORNER,
    width: amount("start", CORNER - GAP),
  });
  Object.assign(part(own, "active").style, {
    left: amount("start", GAP),
    right: amount("rest", GAP),
  });
  Object.assign(part(own, "after").style, {
    left: amount("value", GAP),
    right: -CORNER,
  });
  own.parts = own.parts.map((one) =>
    one.name === "stop"
      ? stop(one, "right")
      : one.name === "start"
        ? stop(one, "left")
        : one,
  );
  return { ...entry, root };
}

/// The bar ends at its value, ends included.
export function progressBar({ compose, facts }) {
  const entry = clone(compose["progress-bar"]);
  const [filled, , rest] = facts
    .probe("progress-bar", "row")
    .filter(([, length]) => length > 2);
  const { width } = facts.size("progress-bar");
  const [indicator, track] = ["indicator", "track"].map((name) =>
    part(entry.root, name),
  );
  agrees(0.4 * width, filled[0] + filled[1], "the end of the bar");
  indicator.style.width = amount("value", 0);
  track.style.left = amount(
    "value",
    agrees(4, rest[0] - 0.4 * width, "the gap after the bar"),
  );
  return entry;
}

/// The first shape of a loading indicator is 33dp wide in Compose and a little wider here.
const COMPOSE_SHAPE = 33;
function larger(root, facts) {
  const { width: box } = facts.size("progress-ring.morphing-indeterminate");
  const marks = facts
    .probe("progress-ring.morphing-indeterminate", "row")
    .filter(([, , paint]) => paint !== "#00000000");
  const [start, end] = [marks[0][0], marks.at(-1)[0] + marks.at(-1)[1]];
  const share = (end - start) / COMPOSE_SHAPE;
  const shape = root.parts.find((one) => one.glyph === "loadingFirst");
  shape.style.inset = Math.round(-50 * box * (share - 1)) / 100;
}

/// The ring stands in a box that leaves 4dp free on each side.
export function progressRing({ compose, facts }) {
  const entry = clone(compose["progress-ring"]);
  const { width } = facts.size("progress-ring");
  const [first] = facts
    .probe("progress-ring", "column")
    .filter(([, , paint]) => paint !== "#00000000");
  const room = agrees(4, first[0], "the room around the ring");
  // The round ends of an arc count to its length, so its middle line starts and ends earlier.
  const { size, stroke } = part(entry.root, "indicator").arc;
  const share = (length) =>
    Math.round((length / (Math.PI * (size - stroke))) * 1e4) / 1e4;
  const plain = (one) =>
    ["track", "indicator"].includes(one.name) &&
    one.only.includes("!variant:wavy|morphing|morphing-contained");
  entry.root.style.square = width;
  for (const one of entry.root.parts.filter(plain)) {
    one.style = { ...one.style, inset: room };
    const [end, gap] = [share(stroke / 2), share(stroke / 2 + 4)];
    Object.assign(
      one.arc,
      one.name === "track"
        ? { from: { times: "value", plus: gap }, to: 1 - gap }
        : { from: end, to: { times: "value", plus: -end } },
    );
  }
  larger(entry.root, facts);
  return entry;
}
