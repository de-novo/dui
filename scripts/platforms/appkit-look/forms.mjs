// An entry of a form: its title, and beside it a field with the old square bezel. The rest of the
// text fields draw one round box, so the entry is a variant of its own inside their look.
import { cellWidth, text } from "../../../target/look-tools/look-facts.cjs";

const [ENTRY, OFF] = ["text-field.form", "text-field.form-disabled"];
const FORM = "variant:form";
/// The font AppKit falls back to: the cell of a form states none.
const FONT = "Helvetica, system-ui";
/// The room beside the title: two points at each end inside `NSFormCell.titleWidth`, which is 43.04
/// for a text of 39.04, and four more before the box.
const ROOM = { paddingStart: 2, paddingEnd: 6 };
/// Where the box begins beside the measured title.
const BOX = 47;

/// The lines of the bezel in the order AppKit lays them, by the probe that holds their color.
/// The upper ones run over the ends of the sides.
const LINES = [
  ["sideInner", { top: 2, bottom: 1, left: 1, width: 1 }],
  ["sideInner", { top: 2, bottom: 1, right: 1, width: 1 }],
  ["side", { top: 1, bottom: 0, left: 0, width: 1 }],
  ["side", { top: 1, bottom: 0, right: 0, width: 1 }],
  ["topLast", { top: 2, left: 2, right: 2, height: 1 }],
  ["bottomInner", { bottom: 1, left: 2, right: 2, height: 1 }],
  ["topInner", { top: 1, left: 1, right: 1, height: 1 }],
  ["bottom", { bottom: 0, left: 1, right: 1, height: 1 }],
  ["top", { top: 0, left: 0, right: 0, height: 1 }],
];

function bezel(facts) {
  const token = (probe) => `form${probe[0].toUpperCase()}${probe.slice(1)}`;
  return LINES.map(([probe, place], index) => ({
    name: `line-${index + 1}`,
    source: "measured",
    style: { position: "absolute", ...place, background: facts.color(token(probe), ENTRY, probe) },
    when: [{ if: ["disabled"], style: { background: facts.color(`${token(probe)}Disabled`, OFF, probe) } }],
  }));
}

/// Adds the entry of a form to the look of a text field, whose own words it takes into its box.
export function formEntry(look, facts) {
  const { height } = facts.frame(ENTRY);
  const words = facts.probe(ENTRY, "words");
  const { root } = look;
  root.when = [...root.when, { if: [FORM], style: { ...cellWidth(), height, paddingStart: 0, paddingEnd: 0, background: "#00000000", borderRadius: 0, boxShadow: "none" } }];
  const written = root.parts;
  root.parts = [
    ...written.map((part) => ({ ...part, only: [`!${FORM}`] })),
    { ...text("title", "label"), only: [FORM, "slot:label"], style: { whiteSpace: "nowrap", ...ROOM } },
    {
      name: "box",
      source: "measured",
      only: [FORM],
      style: { position: "relative", grow: 1, height: "fill", alignItems: "center", paddingStart: words.x - BOX, paddingBottom: 1, background: "$textBackground", fontFamily: FONT, fontSize: 12 },
      parts: [...bezel(facts), ...written.map((part) => ({ ...part, name: `box-${part.name}` }))],
    },
  ];
  return look;
}
