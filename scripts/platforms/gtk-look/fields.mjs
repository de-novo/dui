// Fields that take text: one filled box, with a ring while it has the focus.
import { DISABLED, FAINT, look, mark, ringInside, selectedText } from "./shared.mjs";
import { disabled } from "./buttons.mjs";

const DIMMED = 0.7;
const line = { grow: 1, shrink: 1, minWidth: 0, whiteSpace: "nowrap" };

const words = (facts) => [
  { name: "text", style: line, slot: "text" },
  { name: "content", style: line, slot: "content" },
  { name: "placeholder", only: ["!slot:text|content"], style: { ...line, opacity: facts.dims("text-field-placeholder", "$text", FAINT) }, slot: "placeholder" },
  { name: "space", only: ["!slot:text|content|placeholder"], style: { grow: 1 } },
];

/// A field that the app draws without a frame, such as one in a cell: its text alone.
const frameless = (facts) => {
  const [frame, word] = [facts.size("text-field-without-frame"), facts.node("text-field-without-frame", "text")];
  return [{ if: ["has:without-frame"], style: { background: facts.paint("text-field-without-frame", "fill", "#00000000"), borderRadius: 0, minHeight: frame.height, paddingX: word.x } }];
};

function box(facts, parts, open) {
  const [frame, word] = [facts.size("text-field"), facts.node("text-field", "text")];
  const [icon, beside] = [facts.node("text-field-icons", "image"), facts.node("text-field-icons", "text")];
  return look(
    {
      name: "box",
      type: "body",
      style: { alignItems: "center", minHeight: frame.height, width: "fit", borderRadius: facts.radius("text-field"), background: facts.share("text-field", "fill"), color: facts.ink("text-field", "text", "$text"), paddingX: word.x, gap: beside.x - icon.x - icon.width },
      when: [
        { if: ["focused"], style: ringInside("$accentText/0.5") },
        { if: ["error"], style: { background: facts.share("text-field-error", "fill", "errorText"), color: facts.ink("text-field-error", "text", "$errorText") } },
        { if: ["error", "focused"], style: ringInside("$errorText/0.5") },
        disabled,
        ...frameless(facts),
      ],
      parts,
    },
    open,
  );
}

/// The line of a field that shows how far a task is.
function progress(facts) {
  const [frame, done] = [facts.size("text-field-progress"), facts.node("text-field-progress", "trough")];
  return {
    name: "progress",
    only: ["has:progress"],
    style: { position: "absolute", left: done.x, right: frame.width - done.x - done.width, top: done.y, height: done.height },
    parts: [{ name: "done", style: { height: done.height, width: { times: "progress", percent: 100 }, background: facts.paint("text-field-progress", "progress", "$accent") } }],
  };
}

const slotted = (name) => ({ name, only: [`slot:${name}`], style: { opacity: DIMMED }, when: [{ if: [`has:${name}-disabled`], style: { opacity: DIMMED * DISABLED } }], slot: name });

export const textField = (facts) => box(facts, [slotted("leading-icon"), ...words(facts), slotted("trailing-icon"), progress(facts)]);

const SHAPE = "The outline of the symbolic icon; an equivalent simple shape is drawn";

/// The sign that GTK writes for each one of a password, as the host's text shows (`●●●`),
/// unless the app names one.
export const hidden = (parts) => parts.map((part) => (part.slot === "text" ? { ...part, when: [...(part.when ?? []), { if: ["!styled:textMask"], style: { textMask: '"●"' } }] } : part));

export const passwordField = (facts) => box(facts, [...hidden(words(facts)), { ...mark("peek", "eye", { opacity: DIMMED }), only: ["!has:plain"] }], [SHAPE]);

export const searchField = (facts) =>
  box(facts, [mark("search", "search", { opacity: DIMMED }), ...words(facts), { ...mark("clear", "clear", { opacity: DIMMED }), only: ["slot:text|content"] }], [SHAPE]);

/// A button of a spin button that has nowhere to go is dimmer than a disabled control.
const AT_END = 0.3;

/// The field in place of a cell that the user edits is lower and has square corners. `edge` is that of the field.
export function numberCell(facts, edge = 0) {
  const text = facts.case("tree-edited-spin-0").parts.nodes.find(({ name }) => name === "text");
  return { if: ["has:cell"], style: { minHeight: text.frame.height, height: text.frame.height, width: "fill", borderRadius: 0, paddingStart: text.content.x - edge, paddingY: 0 } };
}

export function numberField(facts) {
  const base = box(facts, []);
  const [field, less, more] = [facts.node("number-field", "text"), facts.node("number-field", "button"), facts.node("number-field", "button", 1)];
  const inner = facts.case("number-field").parts.nodes.find(({ name }) => name === "text").content;
  const step = (name, glyph, ends) => ({
    name,
    style: { alignItems: "center", justifyContent: "center", width: less.width, height: less.height, borderLeftWidth: 1, borderLeftStyle: "solid", borderLeftColor: "$text/0.1" },
    when: [...ends.map((end) => ({ if: end, style: { opacity: AT_END } })), { if: ["has:cell"], style: { height: facts.node("tree-edited-spin-0", "spinbutton").height } }],
    parts: [mark("mark", glyph)],
  });
  const shown = { ...line, minWidth: inner.width };
  base.root.style = { ...base.root.style, paddingX: undefined, paddingStart: inner.x, gap: field.width - inner.x - inner.width };
  base.root.parts = [
    { name: "text", only: ["!has:cell"], style: shown, slot: "text" },
    selectedText(["has:cell"]),
    { name: "rest", only: ["has:cell"], style: { grow: 1 } },
    { name: "content", style: shown, slot: "content" },
    { name: "zero", only: ["!slot:text|content"], style: shown, text: "0" },
    { name: "buttons", parts: [step("less", "minus", [["disabled"], ["has:value", "!above:0"]]), step("more", "plus", [["disabled"], ["is:value=1"]])] },
  ];
  if (more.x - less.x !== less.width) throw new Error("the buttons of a spin button do not touch");
  base.root.when.push(numberCell(facts));
  return base;
}

export const textArea = (facts) =>
  look({
    name: "box",
    type: "body",
    style: { width: "fill", background: facts.paint("text-area", "fill", "$view"), color: facts.ink("text-area", "textview", "$text") },
    when: [{ if: ["disabled"], style: { background: "$view/0.5", color: facts.ink("text-area-disabled", "textview", "$text/0.5") } }],
    parts: [
      { name: "text", style: { grow: 1, shrink: 1, minWidth: 0 }, slot: "text" },
      { name: "content", style: { grow: 1, shrink: 1, minWidth: 0 }, slot: "content" },
    ],
  });
