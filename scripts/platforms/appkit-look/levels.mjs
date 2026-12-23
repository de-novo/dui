// The level indicators: bars whose color follows the warning and critical values, and stars.
import { star } from "../shapes.mjs";
import { round } from "./facts.mjs";
import { DRAWN } from "./marks.mjs";

/// The level is past a value: from it upwards when the critical value lies above the warning,
/// from it downwards when it lies below. Equal values mean no levels.
const past = (name, style) => [
  { if: ["below:warning=critical", `!below:value=${name}`], style },
  { if: ["below:critical=warning", `!below:${name}=value`], style },
];

/// How much black AppKit lays over the edge of a bar: the alpha that turns the fill of the bar
/// into the measured edge, the same in both schemes and on every fill.
function shade(facts, id) {
  const channel = (name) => parseInt(facts.probe(id, name).slice(1, 3), 16);
  const alpha = Math.round((1 - channel("restEdge") / channel("rest")) * 255);
  return `#000000${alpha.toString(16).padStart(2, "0")}`;
}

const BARS = "variant:continuous|linear";

/// The parts of a bar: a track with its filled part, or a row of cells.
function bar(facts) {
  const id = (name) => `gauge.continuous${name ? `-${name}` : ""}`;
  const shape = facts.probe(id("none"), "shape");
  const corner = round(Math.sqrt((shape.width * shape.height - shape.area) / (4 - Math.PI)));
  const place = { position: "absolute", top: 0, left: 0, height: shape.height, borderRadius: corner };
  const edge = { boxShadow: `inset 0px 0px 0px 0.5px ${shade(facts, id())}` };
  const color = (token, name) => facts.color(token, id(name), "filled");
  const rest = facts.color("gaugeRest", id(), "rest");
  const fill = color("gaugeFine");
  const levels = [
    ...past("warning", { background: color("gaugeWarning", "warning") }),
    ...past("critical", { background: color("gaugeCritical", "critical") }),
  ];
  const part = (name, only, style, rest = {}) => ({ name, source: "measured", only: [only], style, ...rest });
  return {
    name: "bar",
    style: { position: "relative", grow: 1, height: shape.height },
    parts: [
      part("track", BARS, { ...place, right: 0, background: rest }),
      part("filled", BARS, { ...place, width: { times: "value", percent: 100 }, background: fill }, { when: levels }),
      part("edge", BARS, { ...place, right: 0, ...edge }),
      part("cell", "variant:discrete", { height: shape.height, borderRadius: corner, ...edge, grow: 1, flexBasis: 0, background: rest }, {
        repeat: "steps",
        when: [
          { if: ["reaches:level=1"], style: { background: fill } },
          ...levels.map((entry) => ({ ...entry, if: ["reaches:level=1", ...entry.if] })),
        ],
      }),
    ],
  };
}

/// A capacity bar: `continuous` is one track with its filled part, `discrete` a row of cells.
/// `linear` is the gauge of SwiftUI, the first with labels around it.
export function gauge(facts) {
  const { height } = facts.frame("gauge.continuous");
  const words = (slot, style = {}) => ({ name: slot, only: [`slot:${slot}`], style: { whiteSpace: "nowrap", ...style }, slot });
  return {
    source: "level",
    defaults: { minimum: 0, maximum: 5, value: 0, warning: 0, critical: 0 },
    open: [
      { if: ["has:tickMarks"], what: "The tick marks under the bar" },
      { if: ["!variant:continuous|discrete|linear"], what: "The picture of this style of a gauge, which the AppKit host has not measured" },
    ],
    root: {
      name: "root",
      style: { width: "fill", direction: "column", alignItems: "stretch", height, color: "$label" },
      when: [{ if: ["variant:linear"], style: { height: "auto", justifyContent: "center", lineHeight: 16 } }],
      parts: [
        words("label", { alignSelf: "center", marginBottom: 8 }),
        { name: "row", style: { alignItems: "center", gap: 8 }, parts: [words("minimum-label"), bar(facts), words("maximum-label")] },
        words("value-label", { alignSelf: "center", marginTop: 5 }),
      ],
    },
  };
}

/// A row of stars, or of the pictures the app gives. A picture for the filled places alone
/// shows pale in the empty ones.
export function rating(facts) {
  const { height } = facts.frame("rating-bar");
  facts.glyph("star", star(facts.probe("rating-bar", "star"), height, "drawn"));
  const ink = (token, name) => facts.color(token, "rating-bar", name);
  const holds = ["reaches:level=0.5"];
  const picture = (slot, only, style = {}) => ({ name: slot, slot, copies: true, only, style });
  return {
    source: "level",
    defaults: { minimum: 0, maximum: 5, value: 0 },
    open: [{ if: ["!slot:filled-icon"], ...DRAWN("The star") }],
    root: {
      name: "row",
      // Every place is as large as the largest picture.
      style: { display: "grid", gridAutoFlow: "column", gridAutoColumns: { kind: "tracks", tracks: [{ fr: 1 }] } },
      parts: [
        {
          name: "place",
          repeat: "steps",
          style: { minWidth: height, minHeight: height, alignItems: "center", justifyContent: "center" },
          parts: [
            {
              name: "star",
              source: "measured",
              only: ["!slot:filled-icon", ...holds],
              glyph: "star",
              style: { square: height, color: ink("star", "filled") },
            },
            {
              name: "empty-star",
              source: "measured",
              only: ["!slot:filled-icon|empty-icon", ...holds.map((one) => `!${one}`)],
              glyph: "star",
              style: { square: height, color: ink("starEmpty", "rest") },
            },
            picture("filled-icon", holds),
            picture("empty-icon", ["!reaches:level=0.5"]),
            picture("filled-icon", ["!slot:empty-icon", "!reaches:level=0.5"], { opacity: 0.25 }),
          ],
        },
      ],
    },
  };
}
