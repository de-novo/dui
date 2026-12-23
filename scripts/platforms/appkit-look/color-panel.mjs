// The color panel with its wheel. AppKit paints the wheel from the hue, the saturation and the
// brightness of the color, in the color space of the display; here that is sRGB.
import { glass, radius, rim } from "./bars.mjs";
import { MIDDLE, percent, seeThrough } from "./colors.mjs";
import { round } from "./facts.mjs";
import { DRAWN } from "./marks.mjs";
import { lightDisc, windowLights } from "./paint.mjs";

const WHITE = "color-picker-white";
const [ONE, OPAQUE] = ["has:single", "has:opaque"];
const FILL = { position: "absolute", left: 0, top: 0, right: 0, bottom: 0 };
const layers = (...paints) => ({ kind: "fillLayers", layers: paints.map((paint) => ({ paint })) });
const line = (angle, ...colors) => ({ kind: "linearGradient", angle, stops: colors.map((color, at) => ({ color, start: percent((at * 100) / (colors.length - 1)) })) });
/// What the platform's faint line lets through of the things it lies on.
const RIM = "$tertiaryLabel";

/// The pure color of a hue, as `#rrggbb`.
function pure(hue) {
  const channel = (from) => {
    const at = (from + hue / 60) % 6;
    return Math.round((1 - Math.min(Math.max(Math.min(at, 4 - at), 0), 1)) * 255);
  };
  return `#${[5, 3, 1].map((from) => channel(from).toString(16).padStart(2, "0")).join("")}`;
}

/// The hues of the wheel, clockwise from the top. Between two of the six pure colors AppKit turns
/// slowly near each and fast in the middle: by 3t² - 2t³ of the way at the share t.
function around() {
  const step = 5;
  const stops = Array.from({ length: 360 / step + 1 }, (_, at) => {
    const angle = (450 - at * step) % 360;
    const share = (angle % 60) / 60;
    return { color: pure(angle - (angle % 60) + 60 * share * share * (3 - 2 * share)), start: percent(round((at * step * 100) / 360)) };
  });
  return { kind: "conicGradient", fromAngle: 0, center: MIDDLE, stops };
}

/// The wheel in its box, which is a point wider on each side.
function wheel(facts) {
  const disc = { position: "absolute", left: 1, top: 1, right: 1, bottom: 1, borderRadius: 999 };
  const white = { kind: "radialGradient", shape: "circle", extent: "closestSide", center: MIDDLE, stops: [{ color: "#ffffff", start: percent(0) }, { color: "#ffffff00", start: percent(100) }] };
  // Two arms of 15 points and a ring of 11, a point wide.
  facts.glyph("color-cross", { viewBox: "0 0 15 15", d: "M7.5 0V15M0 7.5H15M7.5 2.5A5 5 0 0 1 7.5 12.5A5 5 0 0 1 7.5 2.5", source: "drawn", stroke: 1 });
  // Its offset from the middle of the wheel is cut to whole points. On the dark half of the
  // brightness it adds to what is behind it, and takes from it on the bright half.
  const place = (edge) => ({ [edge]: { times: `wheel-${edge}`, percent: 100, dp: -2, plus: -6.5, floor: true } });
  const nearer = (edge, other) => [{ if: [`less:wheel-${edge}=0.5`], style: place(other) }, { if: [`!less:wheel-${edge}=0.5`], style: place(edge) }];
  return {
    name: "wheel",
    source: "measured",
    style: { position: "relative", height: "fill", aspectRatio: 1 },
    parts: [
      { name: "hues", source: "measured", style: { ...disc, fillLayers: layers(around(), white) } },
      { name: "shade", style: { ...disc, background: "#000000", opacity: { times: "brightness", by: -1, plus: 1 } } },
      { name: "edge", style: { ...disc, border: 1, borderColor: RIM } },
      {
        name: "cross",
        source: "measured",
        glyph: "color-cross",
        style: { position: "absolute", width: 15, height: 15, color: "#7b7b7b", blendMode: "plus-darker" },
        when: [...nearer("left", "right"), ...nearer("top", "bottom"), { if: ["less:brightness=0.5"], style: { blendMode: "plus-lighter" } }],
      },
    ],
  };
}

/// The bar from the color at its brightest to black.
function brightness(facts) {
  const inner = { position: "absolute", left: 1, top: 1, right: 1, bottom: 1, borderRadius: 3 };
  return {
    name: "brightness",
    source: "measured",
    style: { position: "relative", width: 208, height: 13, borderRadius: 4, marginStart: 11, marginTop: 13, marginBottom: 9, shrink: 0 },
    when: [{ if: [OPAQUE], style: { marginBottom: 16 } }],
    parts: [
      { name: "hue", style: { ...inner, background: { author: "accentColor", as: "hue", else: "#ffffff" } } },
      { name: "white", style: { ...inner, background: "#ffffff", opacity: { times: "saturation", by: -1, plus: 1 } } },
      { name: "black", style: { ...inner, fillLayers: layers(line(90, "#00000000", "#000000")) } },
      { name: "edge", style: { ...FILL, borderRadius: 4, border: 1, borderColor: RIM } },
      { name: "middle", source: "measured", style: { position: "absolute", left: 103, top: 0, width: 2, height: 3, background: "$label" } },
      { name: "knob", source: "measured", style: { position: "absolute", left: { times: "brightness", by: -200, plus: 200 }, top: -2, width: 8, height: 16, borderRadius: 4, background: facts.color("colorKnob", WHITE, "knob"), boxShadow: "0px 0.5px 1px 0px #0000004d" } },
    ],
  };
}

function opacity() {
  return {
    name: "opacity",
    source: "measured",
    only: [`!${OPAQUE}`],
    style: { position: "relative", height: 48, shrink: 0 },
    parts: [
      { name: "label", source: "measured", style: { position: "absolute", left: 10, top: 0.5, fontSize: 11, lineHeight: 14, whiteSpace: "nowrap", color: "$label" }, text: "Opacity" },
      { name: "slider", style: { position: "absolute", left: 10, top: 18, width: 152 }, use: { kind: "slider", variant: "ticks", size: "small", numbers: { minimum: 0, maximum: 1, value: { times: "opacity" }, tickMarks: 3 }, inherit: ["inactive"] } },
      { name: "field", style: { position: "absolute", left: 170, top: 16, width: 50 }, use: { kind: "text-field", size: "small", inherit: ["inactive"] } },
      { name: "share", source: "measured", style: { position: "absolute", left: 170, top: 16, width: 50, height: 22, alignItems: "center", justifyContent: "center", fontSize: 11, color: "$label", whiteSpace: "nowrap" }, text: "{opacity}%" },
    ],
  };
}

/// The color, the button that picks one from the screen, and the colors that the user keeps.
function kept(facts) {
  const box = { position: "absolute", width: 13, height: 13, border: 1, borderColor: RIM, borderRadius: 2.5 };
  // A bulb on a collar, and the tube below them as an outline with a filled tip.
  facts.glyph("color-pipette", { viewBox: "0 0 14 15", d: "M6.4 5.1L6.9 4.7L8.4 4.6L9.2 3A2.15 2.15 0 1 1 12.3 5.7L10.7 6.9L10.5 8.3L9.9 8.8L9.3 8.7L6.4 5.8ZM6.7 6.7L.7 12.7L0 14.2L.3 14.7L2 14.3L2.8 14L8.4 8.4L7.9 7.9L2.6 13.2L1.5 12.9L7.2 7.2Z", source: "drawn" });
  return {
    name: "kept",
    source: "measured",
    style: { position: "relative", height: 77, shrink: 0 },
    parts: [
      {
        name: "well",
        source: "measured",
        style: { position: "absolute", left: 17, top: 6, width: 33, height: 31, borderRadius: 6 },
        parts: [
          { ...seeThrough(33 / 31), style: { ...seeThrough(33 / 31).style, borderRadius: 6 } },
          { name: "color", style: { ...FILL, borderRadius: 6, background: { author: "accentColor", else: "#ffffff" }, border: 1, borderColor: RIM } },
        ],
      },
      { name: "pipette", source: "measured", glyph: "color-pipette", style: { position: "absolute", left: 57, top: 13, width: 14, height: 15, color: "$secondaryLabel" } },
      ...Array.from({ length: 30 }, (_, at) => ({ name: "place", source: "measured", style: { ...box, left: 80 + 14 * (at % 10), top: 8 + 14 * Math.floor(at / 10) } })),
    ],
  };
}

/// The close, minimize and zoom buttons of a window of tools, from the place of the first one.
export const toolLights = (facts, left, top) => ({
  name: "window-buttons",
  style: { position: "absolute", left, top, gap: 7 },
  parts: windowLights(facts, { glyph: "tool-button", side: 10, token: "Tool", from: WHITE }),
});

/// The line over what stands at the foot of a panel.
export const panelLine = (facts) => ({ name: "line", source: "measured", style: { height: 1, shrink: 0, background: facts.color("panelLine", WHITE, "line") } });

/// The buttons of the pickers, each with the picture its picker gives. The first one is chosen.
function pickers(facts) {
  const own = glass(facts);
  const plate = facts.probe("color-picker-bare-pickers", "shape", "dark");
  const [side, corner] = [24, radius(plate)];
  return {
    name: "pickers",
    source: "measured",
    only: [`!${ONE}`],
    style: { position: "absolute", left: 0, right: 0, top: 31, justifyContent: "center", gap: 20 },
    parts: [
      {
        name: "picker",
        style: { position: "relative", width: side, height: side, alignItems: "center", justifyContent: "center" },
        repeat: "slot:pickers",
        parts: [
          { name: "plate", source: "measured", only: ["first"], style: { position: "absolute", left: (side - plate.width) / 2, top: plate.y - 31, width: plate.width, height: plate.height, borderRadius: corner, background: own.fill, boxShadow: own.shadow }, when: [{ if: ["inactive"], style: { boxShadow: "none" } }], parts: [rim(own.rim, corner)] },
          { name: "picture", style: { position: "relative" }, slot: "item" },
        ],
      },
    ],
  };
}

export function colorPanel(facts) {
  const { width, height } = facts.frame(WHITE);
  const tall = facts.frame("color-picker-pickers").height;
  facts.glyph("tool-button", lightDisc(10));
  return {
    source: "colorPanel",
    defaults: { saturation: 0, brightness: 1, "wheel-left": 0.5, "wheel-right": 0.5, "wheel-top": 0.5, "wheel-bottom": 0.5, opacity: 1 },
    open: [
      { if: ["!accent:any"], what: "The chosen color unless the app gives one: a new panel starts with white" },
      { if: [`!${ONE}`, "!slot:pickers"], what: "The pictures on the buttons of the system's pickers are Apple's own artwork, and no public API names them" },
      { what: "The colors that the user keeps in the panel, and a picker other than the wheel" },
      DRAWN("The pipette"),
    ],
    root: {
      name: "panel",
      source: "measured",
      style: { position: "relative", direction: "column", alignItems: "stretch", width, height: tall, color: "$label" },
      when: [{ if: [ONE], style: { height } }],
      parts: [
        {
          name: "bar",
          source: "measured",
          style: { position: "relative", height: 24 + tall - height, shrink: 0 },
          when: [{ if: [ONE], style: { height: 24 } }],
          parts: [
            toolLights(facts, 8, 8),
            { name: "title", source: "measured", style: { position: "absolute", left: 0, right: 0, top: 5, justifyContent: "center", fontSize: 11, lineHeight: 14, whiteSpace: "nowrap", color: facts.color("toolTitle", WHITE, "title", "color") }, text: "Colors" },
            pickers(facts),
          ],
        },
        {
          name: "content",
          style: { direction: "column", alignItems: "stretch", grow: 1, height: 0, paddingX: 10 },
          parts: [
            // A wheel of odd width stands half a point left of the middle.
            { name: "space", style: { grow: 1, height: 0, marginTop: 10, marginEnd: 1, justifyContent: "center", alignItems: "start" }, when: [{ if: [OPAQUE], style: { marginEnd: 0 } }], parts: [wheel(facts)] },
            brightness(facts),
            opacity(),
            { name: "accessory", only: ["slot:accessory"], style: { shrink: 0, justifyContent: "center" }, slot: "accessory" },
            panelLine(facts),
          ],
        },
        kept(facts),
      ],
    },
  };
}
