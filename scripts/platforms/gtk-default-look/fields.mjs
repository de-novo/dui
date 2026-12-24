// The fields of GTK's own theme: a box with an edge, and a ring on it while it has the focus.
import { hidden, numberCell } from "../gtk-look/fields.mjs";
import { FAINT, look, mark, selectedText } from "../gtk-look/shared.mjs";
import { EDGE, NONE, box, ring } from "./boxes.mjs";

const line = { grow: 1, shrink: 1, minWidth: 0, whiteSpace: "nowrap" };

const words = [
  { name: "text", style: line, slot: "text" },
  { name: "content", style: line, slot: "content" },
  { name: "placeholder", only: ["!slot:text|content"], style: { ...line, opacity: FAINT }, slot: "placeholder" },
  { name: "space", only: ["!slot:text|content|placeholder"], style: { grow: 1 } },
];

/// Without a frame the text stands alone, with the room of the line around it kept.
const frameless = (facts) => {
  const id = "text-field-without-frame";
  const [frame, word] = [facts.size(id), facts.node(id, "text")];
  return [{ if: ["has:without-frame"], style: { background: facts.paint(id, "fill", "#00000000"), borderColor: "#00000000", borderRadius: 0, minHeight: frame.height, paddingX: word.x - EDGE } }];
};

function field(facts, parts, open) {
  const id = "text-field";
  const [frame, word] = [facts.size(id), facts.node(id, "text")];
  const [icon, beside] = [facts.node(`${id}-icons`, "image"), facts.node(`${id}-icons`, "text")];
  const radius = facts.radius(id);
  facts.paint(`${id}-focused`, "ring", "$ring over $view");
  facts.paint(`${id}-error-focused`, "ring", "$errorText/0.5 over $view");
  return look(
    {
      name: "box",
      type: "body",
      style: { alignItems: "center", minHeight: frame.height, width: "fit", border: EDGE, borderRadius: radius, ...box(facts, id, { edge: "$line", fill: "$view", below: NONE }), color: facts.ink(id, "text", "$viewText"), paddingX: word.x - EDGE, gap: beside.x - icon.x - icon.width },
      when: [
        { if: ["error"], style: { color: facts.ink(`${id}-error`, "text", "$errorText") } },
        { if: ["disabled"], style: { ...box(facts, `${id}-disabled`, { edge: "$line", fill: "$dim", below: NONE }), color: facts.ink(`${id}-disabled`, "text", "$dimText") } },
        ...frameless(facts),
      ],
      parts: [...parts, { ...ring("$ring", radius, ["focused", "!error"]), when: [{ if: ["has:without-frame"], style: { borderRadius: 0 } }] }, { ...ring("$errorText/0.5", radius, ["focused", "error"]), name: "error-ring" }],
    },
    open,
  );
}

/// The line of a field that shows how far a task is.
function progress(facts) {
  const id = "text-field-progress";
  const [frame, done] = [facts.size(id), facts.node(id, "trough")];
  return {
    name: "progress",
    only: ["has:progress"],
    style: { position: "absolute", left: done.x - EDGE, right: frame.width - done.x - done.width - EDGE, top: done.y - EDGE, height: done.height },
    parts: [{ name: "done", style: { height: done.height, width: { times: "progress", percent: 100 }, background: facts.paint(id, "progress", "$accent") } }],
  };
}

/// An icon in a field, half as strong when it cannot be used.
const DIMMED = { opacity: 0.5 };
const slotted = (name) => ({ name, only: [`slot:${name}`], style: { color: "$iconText" }, when: [{ if: ["disabled"], style: DIMMED }, { if: [`has:${name}-disabled`], style: DIMMED }], slot: name });
const own = (name, glyph, conditions) => ({ ...mark(name, glyph, { color: "$iconText" }), when: [{ if: ["disabled"], style: DIMMED }], ...(conditions ? { only: conditions } : {}) });

export const textField = (facts) => field(facts, [slotted("leading-icon"), ...words, slotted("trailing-icon"), progress(facts)]);

const SHAPE = "The outline of the symbolic icon; an equivalent simple shape is drawn";
export const passwordField = (facts) => field(facts, [...hidden(words), own("peek", "eye", ["!has:plain"])], [SHAPE]);
export const searchField = (facts) => field(facts, [own("search", "search"), ...words, own("clear", "clear", ["slot:text|content"])], [SHAPE]);

export function numberField(facts) {
  const id = "number-field";
  const base = field(facts, []);
  const [text, less, more] = [facts.node(id, "text"), facts.node(id, "button"), facts.node(id, "button", 1)];
  const inner = facts.case(id).parts.nodes.find(({ name }) => name === "text").content;
  facts.paint(id, "lines.0", "$line/0.3 over $view");
  facts.paint(id, "icons.0.color", "$dimText/0.15 over $view");
  const step = (name, glyph, end) => ({
    name,
    style: { alignItems: "center", justifyContent: "center", width: less.width, height: less.height, borderLeftWidth: EDGE, borderLeftStyle: "solid", borderLeftColor: "$line/0.3", color: "$stepText" },
    when: [...[["disabled"], end].map((state) => ({ if: state, style: { color: "$dimText/0.15" } })), { if: ["has:cell"], style: { height: facts.node("tree-edited-spin-0", "spinbutton").height } }],
    parts: [mark("mark", glyph)],
  });
  const shown = { ...line, minWidth: inner.width };
  base.root.style = { ...base.root.style, paddingX: undefined, paddingStart: inner.x - EDGE, gap: text.x + text.width - inner.x - inner.width };
  base.root.parts = [
    { name: "text", only: ["!has:cell"], style: shown, slot: "text" },
    selectedText(["has:cell"], true),
    { name: "rest", only: ["has:cell"], style: { grow: 1 } },
    { name: "content", style: shown, slot: "content" },
    { name: "zero", only: ["!slot:text|content"], style: shown, text: "0" },
    { name: "buttons", parts: [step("less", "minus", ["has:value", "!above:0"]), step("more", "plus", ["is:value=1"])] },
    ...base.root.parts,
  ];
  if (more.x - less.x !== less.width) throw new Error("the buttons of a spin button do not touch");
  // The ring of an edited cell lies on the field itself, without the line around it.
  base.root.when.push(numberCell(facts, EDGE), { if: ["has:cell"], style: { borderColor: "#00000000" } });
  return base;
}

export const textArea = (facts) =>
  look({
    name: "box",
    type: "body",
    style: { width: "fill", background: facts.paint("text-area", "fill", "$view"), color: facts.ink("text-area", "textview", "$viewText") },
    when: [{ if: ["disabled"], style: { background: facts.paint("text-area-disabled", "low", "$dim"), color: facts.ink("text-area-disabled", "textview", "$dimText") } }],
    parts: ["text", "content"].map((name) => ({ name, style: { grow: 1, shrink: 1, minWidth: 0 }, slot: name })),
  });
