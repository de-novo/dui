// The color well in its three styles, and the wheel of colors that it shares with the buttons
// of the Touch Bar.
import { round, sized } from "../../../target/look-tools/look-facts.cjs";
import { text } from "./shared.mjs";

export const percent = (value) => ({ value, unit: "percent" });
const px = (value) => ({ value, unit: "px" });
/// A part that covers the one it stands in.
export const FULL = { position: "absolute", left: 0, top: 0, right: 0, bottom: 0 };
export const layers = (...paints) => ({ kind: "fillLayers", layers: paints.map((paint) => ({ paint })) });
/// Colors in even steps along a line.
export const line = (angle, ...colors) => ({ kind: "linearGradient", angle, stops: colors.map((color, at) => ({ color, start: percent((at * 100) / (colors.length - 1)) })) });
export const MIDDLE = { x: { alignment: 0.5 }, y: { alignment: 0.5 } };

/// The hues of a wheel, clockwise from the top, read from the probes `hue0`, `hue1` and so on.
export const hues = (facts, token, id, count = 12) =>
  Array.from({ length: count }, (_, at) => facts.color(`${token}${String.fromCharCode(65 + at)}`, id, `hue${at}`));

/// The hues around the middle, as a layer of a fill.
export function wheel(around) {
  const stops = [...around, around[0]].map((color, at) => ({ color, start: percent(round((at * 100) / around.length)) }));
  return { paint: { kind: "conicGradient", fromAngle: 0, center: MIDDLE, stops } };
}

const id = (variant, size) => ["color-button", variant].filter(Boolean).join(".") + `-${size}`;
/// How far the rim of the plain well reaches in.
const RIM = 3;
/// How far from the middle of the wheel its white reaches, in a well of any size.
const WHITE = 8;
const FADED = [{ if: ["disabled"], style: { opacity: 0.5 } }];

/// Lays a style out for each size, under the conditions of a variant.
function perSize(style, ...only) {
  const { regular, entries } = sized(style);
  return { style: regular, when: entries.map((one) => ({ ...one, if: [...only, ...one.if] })) };
}

/// What a color that lets something through lies on: black and white, which meet in a line through
/// the middle that goes `across` points to the side for each up.
export function seeThrough(across) {
  const stops = [
    { color: "#000000", start: percent(0), end: percent(50) },
    { color: "#ffffff", start: percent(50), end: percent(100) },
  ];
  const angle = round(180 - (Math.atan(1 / across) * 180) / Math.PI);
  return { name: "under", source: "measured", only: ["accent:clear"], style: { ...FULL, borderRadius: "inherit", fillLayers: { kind: "fillLayers", layers: [{ paint: { kind: "linearGradient", angle, stops } }] } } };
}

/// The color that the application chose.
function swatch(variant, conditions, across, place) {
  const { style, when } = perSize(place);
  return {
    name: `${variant}-color`,
    source: "measured",
    only: conditions,
    style: { position: "absolute", ...style },
    when: [...when, ...FADED],
    parts: [
      seeThrough(across),
      { name: "color", source: "measured", style: { ...FULL, borderRadius: "inherit", background: { author: "accentColor", else: "#000000" }, border: 1, borderColor: "#0000001a" } },
    ],
  };
}

/// The button that opens the color panel.
function opener(facts, height, corner) {
  const expanded = (size) => id("expanded", size);
  const around = hues(facts, "wellHue", expanded("extraLarge"), 24);
  const white = { kind: "radialGradient", shape: "circle", extent: "closestSide", center: MIDDLE, stops: [{ color: "#ffffff", start: px(0) }, { color: "#ffffff00", start: px(WHITE) }] };
  const box = perSize((size) => ({ width: height(size), borderRadius: corner(size) }));
  const disc = perSize((size) => {
    const room = facts.probe(expanded(size), "room");
    const side = height(size) - 2 * Math.round(room.x + room.width - (facts.frame(expanded(size)).width - height(size)));
    return { width: side, height: side, borderRadius: side / 2 };
  });
  return {
    name: "button",
    source: "measured",
    only: ["variant:expanded"],
    style: { position: "absolute", right: 0, top: 0, bottom: 0, alignItems: "center", justifyContent: "center", background: facts.color("wellButton", expanded("regular"), "button"), ...box.style },
    when: [...box.when, { if: ["disabled"], style: { background: facts.color("wellButtonDisabled", `${expanded("regular")}-disabled`, "button") } }],
    // The hues of a disabled well fade, the white over them does not.
    parts: [
      {
        name: "wheel",
        source: "measured",
        style: { position: "relative", ...disc.style },
        when: disc.when,
        parts: [
          { name: "hues", source: "measured", style: { ...FULL, borderRadius: "inherit", fillLayers: { kind: "fillLayers", layers: [wheel(around)] } }, when: FADED },
          { name: "white", source: "measured", style: { ...FULL, borderRadius: "inherit", fillLayers: { kind: "fillLayers", layers: [{ paint: white }] } } },
        ],
      },
    ],
  };
}

export function colorWell(facts) {
  const height = (size) => facts.frame(id(undefined, size)).height;
  const corner = (size) => Math.round(facts.probe(id("expanded", size), "corner"));
  const whole = perSize((size) => ({ width: 2 * height(size), height: height(size), borderRadius: height(size) / 2 }));
  const wide = perSize((size) => ({ width: facts.frame(id("expanded", size)).width }), "variant:expanded");
  facts.add("wellRim", { light: "#00000019", dark: "#ffffff19", source: "measured" });
  return {
    source: "colorWell",
    open: [{ if: ["!accent:any"], what: "The chosen color unless the app gives one" }],
    root: {
      name: "row",
      style: { alignItems: "center", gap: 8, color: "$label" },
      parts: [
        text("label", "label"),
        {
          name: "well",
          source: "measured",
          style: { position: "relative", shrink: 0, ...whole.style },
          when: [...whole.when, { if: ["variant:expanded"], style: wide.style }, ...wide.when],
          parts: [
            { name: "rim", source: "measured", only: ["!variant:minimal|expanded"], style: { ...FULL, borderRadius: "inherit", background: "$wellRim" }, when: FADED },
            swatch("plain", ["!variant:minimal|expanded"], 2, (size) => ({ left: RIM, top: RIM, right: RIM, bottom: RIM, borderRadius: height(size) / 2 - RIM })),
            swatch("minimal", ["variant:minimal"], 1.5, (size) => ({ left: 0, top: 0, right: 0, bottom: 0, borderRadius: height(size) / 2 })),
            // A point stands between the color and the button.
            swatch("expanded", ["variant:expanded"], 1.5, (size) => ({ left: 0, top: 0, bottom: 0, width: 2 * height(size) - 1, borderRadius: corner(size) })),
            opener(facts, height, corner),
          ],
        },
      ],
    },
  };
}
