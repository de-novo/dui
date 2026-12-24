// The accessory gauges of SwiftUI (GaugeStyle.accessoryLinear, accessoryCircular and their
// capacity styles), which iOS and macOS draw with the same shapes. The hosts of both measured them.
import { round } from "./look-facts.mjs";

const LINEAR = "accessory-linear";
const CAPACITY = "accessory-linear-capacity";
const OPEN_RING = "accessory-circular";
const RING = "accessory-circular-capacity";
const WEIGHTS = { regular: 400, medium: 500, semibold: 600, bold: 700 };
/// The font of the numbers beside the bar: the rounded one that every Apple system has installed.
const ROUNDED = ".SF NS Rounded, ui-rounded, system-ui";
/// What SwiftUI leaves between two views without being told. The bar begins that far from its number.
const SPACE = 8;
const WHOLE = { position: "absolute", left: 0, top: 0, square: "100%" };

const id = (style) => `gauge.${style}`;
const text = (slot, only, style) => ({ name: slot, only: [`slot:${slot}`, ...only], source: "measured", style: { whiteSpace: "nowrap", ...style }, slot });
const typeOf = (one) => ({ fontSize: one.fontSize, lineHeight: one.lineHeight, fontWeight: WEIGHTS[one.weight] });

/// The texts a style does not draw. Without a place here they would stand after the gauge.
const silent = (style, slots) => slots.map((slot) => ({ name: `no-${slot}`, only: [`variant:${style}`, `slot:${slot}`], source: "measured", style: { display: "none" }, slot }));

/// Hides a circle around a point of the box.
function without(radius, x, y) {
  const at = (value) => ({ value, unit: "dp" });
  const stop = (color, value) => ({ color, start: at(round(value)) });
  const paint = {
    kind: "radialGradient", shape: "circle", extent: "farthestSide", radius: { x: at(2 * radius), y: at(2 * radius) }, center: { x, y },
    stops: [stop("#00000000", radius - 0.25), stop("#000000ff", radius + 0.25)],
  };
  return { kind: "fillLayers", layers: [{ paint }] };
}

/// A bar with a dot at the value and a space around the dot.
function linear(facts, { color, mark = color, bare }) {
  const [before, dot, after] = facts.probe(id(LINEAR) + bare, "bar");
  const number = facts.probe(id(LINEAR), "words.minimum");
  const { height } = facts.frame(id(LINEAR));
  const size = dot[1];
  // From the middle of the dot to where the bar goes on.
  const apart = round((after[0] - before[0] - before[1]) / 2);
  const gap = round(facts.probe(id(LINEAR), "filled").x - number.x - number.width - number.bearing);
  const end = (slot) => text(slot, [], { ...typeOf(number), fontFamily: ROUNDED });
  // The dot goes from its own middle to as far from the other end.
  const middle = (plus) => ({ times: "value", percent: 100, dp: -size, plus: round(size / 2 + plus) });
  const side = (name, style, alignment) => ({
    name,
    source: "measured",
    style: { position: "absolute", top: 0, bottom: 0, ...style, background: mark, maskLayers: without(apart, { alignment }, { alignment: 0.5 }) },
  });
  const [start, stop] = [{ borderTopLeftRadius: size / 2, borderBottomLeftRadius: size / 2 }, { borderTopRightRadius: size / 2, borderBottomRightRadius: size / 2 }];
  return {
    name: "linear",
    only: [`variant:${LINEAR}`],
    style: { alignItems: "center", width: "fill", height, gap },
    parts: [
      end("minimum-label"),
      {
        name: "bar",
        style: { position: "relative", grow: 1, height },
        parts: [
          side("before", { left: 0, width: middle(0), ...start }, 1),
          side("after", { right: 0, left: middle(0), ...stop }, 0),
          { name: "dot", source: "measured", style: { position: "absolute", left: middle(-size / 2), top: round((height - size) / 2), square: size, borderRadius: size / 2, background: mark } },
        ],
      },
      end("maximum-label"),
      ...silent(LINEAR, ["label", "value-label"]),
    ],
  };
}

/// The thin bar of iOS.
function thinBar({ height }, { fill, rest }) {
  const bar = (extra) => ({ height, borderRadius: height / 2, ...extra });
  return { name: "track", source: "measured", style: bar({ position: "relative", overflow: "hidden", background: rest }), parts: [{ name: "filled", source: "measured", style: bar({ width: { times: "value", percent: 100 }, background: fill }) }] };
}

/// A bar under the name and over the value, between its ends.
function capacity(facts, colors) {
  const { color, second } = colors;
  const at = id(CAPACITY);
  const [name, value, number, filled] = ["words.label", "words.value", "words.minimum", "filled"].map((probe) => facts.probe(at, probe));
  const bar = colors.bar ?? thinBar(filled, colors);
  // What the bar reaches over and under what it draws.
  const beyond = (bar.style.height - filled.height) / 2;
  const top = (one) => round(one.y - one.top);
  return {
    name: "capacity",
    only: [`variant:${CAPACITY}`],
    style: { alignItems: "center", width: "fill", gap: SPACE, color },
    parts: [
      text("minimum-label", [], typeOf(number)),
      {
        name: "middle",
        style: { direction: "column", grow: 1 },
        parts: [
          text("label", [], { ...typeOf(name), marginBottom: round(filled.y - beyond - top(name) - name.lineHeight) }),
          bar,
          text("value-label", [], { ...typeOf(value), color: second, marginTop: round(top(value) - filled.y - filled.height - beyond) }),
        ],
      },
      text("maximum-label", [], typeOf(number)),
    ],
  };
}

/// The text in the middle of a ring. SwiftUI makes a longer one smaller until it fits a width that
/// the pictures of eight texts give.
const INSIDE = 40;
const inside = (slot, only, one) => ({
  name: "inside",
  only,
  style: { ...WHOLE, alignItems: "center", justifyContent: "center" },
  parts: [text(slot, [], { width: INSIDE, textAlign: "center", textFit: "shrink", ...one })],
});

/// The place of the name under an open ring: "Speed" with 34.1 pt fits, "Tempe…" does not.
const UNDER = 35;
const ONE_LINE = { display: "block", textAlign: "center", overflow: "hidden", inlineTruncation: "ellipsis" };

/// How far each end of the open ring stands from its top, in turns: with numbers at its ends, and
/// with only the name between them. Both are measured from the pictures.
const ENDS = [
  { name: "open-ring", end: 1 / 3, only: ["slot:minimum-label|maximum-label"] },
  { name: "wider-ring", end: 0.378, only: ["!slot:minimum-label|maximum-label"] },
];

/// A ring that is open at the bottom, with a dot at the value and a space around the dot.
function openRing(facts, { color, mark = color, bare }, digits, { name: ring, end, only }) {
  const at = id(OPEN_RING);
  const { width } = facts.frame(at);
  const stroke = facts.probe(at, "across")[0][1];
  const turn = { times: "value", by: 720 * end, plus: -360 * end };
  // Turned back to where the ring begins.
  const start = { times: "value", by: -720 * end };
  const name = facts.probe(at + bare, "words.label");
  const number = facts.probe(at, "words.maximum");
  const low = (slot, side, one) => text(slot, [], { ...typeOf(one), position: "absolute", top: round(one.y - one.top), ...side });
  const edge = round(width - number.x - number.width - number.bearing);
  const under = { left: (width - UNDER) / 2, width: UNDER };
  const turned = (rotate) => ({ ...WHOLE, transformOriginX: "50%", transformOriginY: "50%", transform: { rotate } });
  return {
    name: ring,
    only: [`variant:${OPEN_RING}`, ...only],
    style: { position: "relative", square: width, color },
    parts: [
      {
        name: "around-dot",
        style: { ...turned(turn), maskLayers: without(round(0.86 * stroke), { alignment: 0.5 }, { alignment: 0, offset: { value: stroke / 2, unit: "dp" } }) },
        parts: [{ name: "ring", source: "measured", style: { ...turned(start), color: mark }, arc: { size: width, stroke, from: 0, to: 2 * end, round: true } }],
      },
      { name: "at-dot", style: turned(turn), parts: [{ name: "dot", source: "measured", style: { position: "absolute", left: round((width - stroke) / 2), top: 0, square: stroke, borderRadius: stroke / 2, background: mark } }] },
      inside("value-label", [], digits),
      low("minimum-label", { left: edge }, number),
      low("maximum-label", { right: edge }, number),
      ...(only[0].startsWith("!") ? [low("label", { ...under, ...ONE_LINE }, name)] : silent(OPEN_RING, ["label"])),
    ],
  };
}

/// A whole ring, filled from its top. Its ends are drawn over it once more, as SwiftUI does.
function wholeRing(facts, { color, mark = color, bare }, digits) {
  const at = id(RING);
  const { width } = facts.frame(at);
  const stroke = facts.probe(at, "across")[0][1];
  const name = facts.probe(at + bare, "words.inside");
  const arc = (part, to, style) => ({ name: part, source: "measured", style: { ...WHOLE, color: mark, ...style }, arc: { size: width, stroke, from: 0, to } });
  const end = (rotate) => ({
    name: "end",
    style: { ...WHOLE, transformOriginX: "50%", transformOriginY: "50%", transform: { rotate } },
    parts: [{ name: "dot", source: "measured", style: { position: "absolute", left: round((width - stroke) / 2), top: 0, square: stroke, borderRadius: stroke / 2, background: mark } }],
  });
  return {
    name: "whole-ring",
    only: [`variant:${RING}`],
    style: { position: "relative", square: width, color },
    parts: [
      arc("rest", 1, { color: `${mark}/0.35` }),
      arc("filled", { times: "value" }, {}),
      end(0),
      end({ times: "value", by: 360 }),
      inside("value-label", [], digits),
      // It starts at the size of the measured name and grows at most to that of the value.
      inside("label", ["!slot:value-label"], { ...typeOf(name), textFit: "grow-shrink", textFitMaximumSize: digits.fontSize, textFitStep: 0.01 }),
      ...silent(RING, ["label", "minimum-label", "maximum-label"]),
    ],
  };
}

/// The condition of all these styles, and the part of each. `mark` is the color of the bar and the
/// rings when it is not that of the text, `bar` the bar of a platform whose own is not thin, and
/// `bare` what the host adds to the name of the case with only a name. `sizes` are the fonts of the value in
/// the two rings, which no size of the system has.
export const ACCESSORY = `variant:${[LINEAR, CAPACITY, OPEN_RING, RING].join("|")}`;
export const accessoryGauges = (facts, colors, sizes) => [linear(facts, colors), capacity(facts, colors), ...ENDS.map((one) => openRing(facts, colors, sizes.open, one)), wholeRing(facts, colors, sizes.whole)];
export const ACCESSORY_OPEN = [
  { if: [`variant:${OPEN_RING}|${RING}`], what: "The width of a text in a ring that is made smaller, because its letters stand wider in small sizes of the system font" },
  { if: [`variant:${OPEN_RING}`, "!slot:minimum-label|maximum-label"], what: "A long name under an open ring, which SwiftUI puts in the middle after it is cut" },
  { if: [`variant:${RING}`], what: "The faint shadow at the end of the filled part of a ring, and where its two ends lie over the ring" },
];
