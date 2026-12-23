// The segmented list items of the `compose` look: rows that almost touch, whose corners say
// where in the list they are, and round off while a row is chosen or touched.
import { answer, extend, frame, part, size } from "./entries.mjs";
import { corners } from "./shapes.mjs";
import { layer } from "./state-layers.mjs";

const ROW = "list-row.segmented-compose";
const IS = "variant:segmented";
const TEXTS = { leading: "leading", overline: "overline", "supporting-text": "supporting", trailing: "trailing" };

/// The heights and the gaps of the rows the host laid out.
function geometry(facts) {
  const height = (form) => facts.cases[`${ROW}${form}`].geometry.frame.height;
  const full = `${ROW}-full`;
  const leading = frame(facts, full, "leading");
  const title = facts.cases[full].parts.labels.at(-1).frame;
  return [
    { if: [IS], style: { minHeight: height(""), paddingX: leading.x, paddingY: leading.y, gap: title.x - leading.x - leading.width } },
    { if: [IS, "slot:supporting-text"], style: { minHeight: height("-supporting") } },
    { if: [IS, "slot:overline"], style: { minHeight: height("-overline") } },
    // The tallest rows hold their content at the top.
    { if: [IS, "slot:overline", "slot:supporting-text"], style: { minHeight: height("-full"), alignItems: "start" } },
  ];
}

/// The corners of a row by its place in the list, and in the states that round all of them.
function shapes(facts) {
  const at = (form, name) => size(facts, `${ROW}${form}`, (one) => one.corners[name]);
  const place = (form, ...conditions) => ({ if: [IS, ...conditions], style: corners(at(form, "rest")) });
  const state = (name) => ({ if: [IS, name], style: corners(at("", name)) });
  return [
    place("", "!first", "!last"),
    place("-first", "first", "!last"),
    place("-last", "!first", "last"),
    place("-only", "first", "last"),
    ...["hovered", "focused", "pressed", "selected"].map(state),
  ];
}

export function listRow(entry, facts, tokens) {
  const color = (name) => tokens.of(answer(facts, ROW, (one) => one.colors[name]));
  const states = [["", []], ["selected", ["selected"]], ["disabled", ["disabled"]]];
  const named = (state, name) => (state ? state + name[0].toUpperCase() + name.slice(1) : name);
  return extend(entry, ({ root }) => {
    root.when.push(
      ...geometry(facts),
      ...shapes(facts),
      ...states.map(([state, when]) => ({ if: [IS, ...when], style: { background: color(named(state, "container")), color: color(named(state, "content")) } })),
    );
    for (const [name, fact] of Object.entries(TEXTS)) {
      part(root, name).when = states.map(([state, when]) => ({ if: [IS, ...when], style: { color: color(named(state, fact)) } }));
    }
    // A segment's state layers have its shape and lie over the color of its content.
    root.parts = root.parts.flatMap((one) => {
      if (!["hover", "press", "focus"].includes(one.name)) return [one];
      const segment = layer({ style: { color: color("content") }, when: [{ if: ["selected"], style: { color: color("selectedContent") } }] }, one.name, one.only, Number(one.style.background.split("/")[1]));
      return [{ ...one, only: [...one.only, `!${IS}`] }, { ...segment, only: [...segment.only, IS] }];
    });
  });
}
