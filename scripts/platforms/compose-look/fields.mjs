// The text fields of the `compose` look: their colors, and the places of the label. An empty
// field shows its label where the text goes, unless it has the focus or the application keeps
// the label small (`TextFieldLabelPosition`), and only then its placeholder.
import { caret } from "./caret.mjs";
import { android } from "../../../adapters/native-map/rust.mts";
const { answer, clone, described, extend, part } = android.compose;

const LARGE = "text-field.outlined-compose-label";
const OUTLINED = "variant:outlined";

/// When the label is small. A part shows while all its conditions hold, so there is one copy
/// of a part for each line.
const SMALL = [["slot:text"], ["!slot:text", "focused"], ["!slot:text", "!focused", "is:label-minimized=1"]];

const copies = (one, only, whens) => whens.map((when) => ({ ...clone(one), only: [...only, ...when] }));
const placeholders = (root) => part(root, "texts").parts.filter((one) => one.name === "placeholder");

/// What puts the label over the border. A label in the gap of the border needs none of it.
const PLACE = ["position", "top", "left", "background"];

/// The outline of a field with a small label, in place of the container's own border: the
/// label interrupts its upper side, whatever stands behind the field.
function brokenOutline(container, label, { start, gap }) {
  const rules = container.when.filter((rule) => rule.if.includes(OUTLINED) && (rule.style.border || rule.style.borderColor));
  const radius = container.when.find((rule) => rule.if.join() === OUTLINED).style.borderRadius;
  const side = (name, sides, style, parts) => ({
    name,
    style: { ...style, height: "fill" },
    when: rules.map(({ if: conditions, style: { border, borderColor } }) => ({
      if: conditions.filter((one) => one !== OUTLINED),
      style: { ...(border && { border: sides.map((shown) => (shown ? border : 0)) }), ...(borderColor && { borderColor }) },
    })),
    ...(parts && { parts }),
  });
  const text = Object.fromEntries(Object.entries(label.style).filter(([name]) => !PLACE.includes(name)));
  const widths = rules.filter((rule) => rule.style.border);
  return {
    name: "outline",
    style: { inset: 0 },
    // The outline covers the border the container keeps for its room.
    when: widths.map((rule) => ({ if: rule.if.filter((one) => one !== OUTLINED), style: { inset: -rule.style.border } })),
    parts: [
      side("start", [1, 0, 1, 1], { width: start, borderTopLeftRadius: radius, borderBottomLeftRadius: radius }),
      side("gap", [0, 0, 1, 0], { paddingX: gap }, [{ ...clone(label), style: { ...text, paddingX: 0, marginTop: -label.style.height / 2 } }]),
      side("end", [1, 1, 1, 0], { grow: 1, borderTopRightRadius: radius, borderBottomRightRadius: radius }),
    ],
  };
}

function placeLabels(root, facts) {
  const container = part(root, "container");
  const texts = part(root, "texts");
  const [outlined, filled, placeholder] = ["outline-label", "small-label", "placeholder"].map((name) => part(texts, name));
  const line = facts.cases["text-field-compose-label"].parts.labels[0].frame.height;
  texts.parts = texts.parts.flatMap((one) => {
    if (one === outlined) return [];
    if (one === filled) return copies(one, [`!${OUTLINED}`], SMALL);
    if (one === placeholder) return copies(one, [], [["!slot:text", "!slot:label"], ...SMALL.slice(1).map((when) => [...when, "slot:label"])]);
    return [one];
  });
  // An empty line keeps its room under a small label.
  texts.parts.push(...copies({ name: "line", style: { height: line } }, ["slot:label", "!slot:placeholder"], SMALL.slice(1)));
  // The label on the outline of a field stands half above it, in room of the field's own.
  const { labels } = facts.cases[LARGE].parts;
  const own = facts.cases["text-field.outlined-compose"];
  const room = labels[0].frame.y - (own.geometry.frame.height - line) / 2;
  (root.when ??= []).push({ if: [OUTLINED, "slot:label"], style: { paddingTop: room } });
  const gap = outlined.style.paddingX;
  const label = { ...clone(outlined), only: undefined, style: { ...outlined.style, height: room * 2 } };
  const broken = brokenOutline(container, label, { start: container.style.paddingX - gap, gap });
  container.parts.unshift(...copies(broken, [OUTLINED, "slot:label"], SMALL));
  container.when.push(...SMALL.map((when) => ({ if: [OUTLINED, "slot:label", ...when], style: { borderColor: "#00000000" } })));
  // The outline lies in the room beside the text, and the text keeps its place in any width.
  const sides = container.when.filter((rule) => rule.style.paddingStart || rule.style.paddingEnd);
  for (const { if: when, style: { border } } of container.when.filter((rule) => rule.if.includes(OUTLINED) && rule.style.border)) {
    container.when.push({ if: when, style: { paddingX: container.style.paddingX - border } });
    for (const { if: icon, style } of sides) {
      container.when.push({ if: [...when, ...icon], style: Object.fromEntries(Object.entries(style).map(([side, room]) => [side, room - border])) });
    }
  }
  // The focused line is a stroke thicker, and the text keeps its place.
  const { style: focused } = container.when.find((rule) => rule.if.join() === "focused");
  container.when.push({ if: ["focused", `!${OUTLINED}`], style: { paddingTop: focused.borderBottomWidth - container.style.borderBottomWidth } });
}

/// The caret stands after the text, or where the text will be. The line of the text runs on
/// into it, so it follows the last word of a text of more lines.
function placeCaret(root, facts, tokens) {
  const texts = part(root, "texts");
  const { height } = facts.cases["text-field-compose-label"].parts.labels[0].frame;
  const color = tokens.of(answer(facts, "text-field-compose-focused", (one) => one.colors.cursor));
  const text = part(texts, "text");
  const after = { ...caret(color, height), only: ["focused", "!is:selecting=1"] };
  after.style = { ...after.style, display: "inline-block", verticalAlign: "top" };
  const typed = { name: "typed", only: ["slot:text"], style: { display: "block" }, parts: [{ ...clone(text), style: { ...text.style, display: "inline" } }, after] };
  const before = { ...caret(color, height), only: ["focused", "!slot:text"] };
  const line = { name: "line", only: ["focused", "!slot:text", "!slot:label", "!slot:placeholder"], style: { height } };
  const first = texts.parts.findIndex((one) => ["placeholder", "content", "line"].includes(one.name));
  texts.parts.splice(first, 0, before, line);
  texts.parts = texts.parts.map((one) => (one === text ? typed : one));
}

/// An empty field of a date picker has a higher line than one with a date. What its line has
/// more stands above the pattern, and the caret is as high as the line.
function placeDatePattern(root, facts) {
  const [filled, empty] = [["date-picker.input-compose", "01/10/2025"], ["date-picker.input-compose-empty", ""]].map(
    ([id, words]) => described(facts, id, (one) => one.role === "Button" && one.text === words).frame.height,
  );
  const more = empty - filled;
  const taller = (one, name, size) => (one.when ??= []).push({ if: ["is:date=1", "!slot:text"], style: { [name]: size + more } });
  const container = part(root, "container");
  taller(container, "minHeight", container.style.minHeight);
  const texts = part(root, "texts");
  for (const one of texts.parts.filter(({ name, only = [] }) => name === "caret-place" && only.includes("!slot:text"))) taller(one.parts[0], "height", one.parts[0].style.height);
  for (const one of placeholders(root)) {
    taller(one, "marginTop", 0);
    // Half of its letter spacing stands before the pattern
    // (date-picker.input-compose-empty-light@1x and @2x, the first letter).
    const { letterSpacing } = facts.cases["text-field.outlined-compose"].parts.labels[0].text;
    one.when.push({ if: ["is:date=1", "!slot:text"], style: { textIndent: letterSpacing / 2 } });
  }
}

/// The texts before and after what is typed, beside the lines of the text. They come and go with
/// the placeholder: an empty field that shows its label in place of the text has none of them
/// (`PrefixSuffixTextPadding` and `prefixSuffixAlphaAnimatable` of
/// https://github.com/androidx/androidx/blob/androidx-main/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/internal/TextFieldImpl.kt).
function placeAffixes(root) {
  const AFFIX = { room: 2, color: "$onSurfaceVariant", disabled: "$onSurfaceVariant/0.38" };
  const texts = part(root, "texts");
  const isLabel = (one) => one.name === "small-label" || one.name === "label";
  const affix = (name, side) => ({
    name,
    type: "bodyLarge",
    only: ["!slot:label or slot:text or focused or is:label-minimized=1"],
    style: { color: AFFIX.color, whiteSpace: "nowrap", shrink: 0, [side]: AFFIX.room },
    when: [{ if: ["disabled"], style: { color: AFFIX.disabled } }],
    slot: name,
  });
  const lines = { name: "lines", style: { direction: "column", grow: 1, shrink: 1, minWidth: 0 }, parts: texts.parts.filter((one) => !isLabel(one)) };
  texts.parts = [...texts.parts.filter(isLabel), { name: "typed-row", parts: [affix("prefix", "paddingEnd"), lines, affix("suffix", "paddingStart")] }];
}

/// A disabled filled field keeps its container, and a field's placeholder takes its color in
/// each state (`TextFieldDefaults.colors`, `OutlinedTextFieldDefaults.colors`).
export function textField(base, facts, tokens) {
  return extend(base, (entry) => {
    placeLabels(entry.root, facts);
    placeCaret(entry.root, facts, tokens);
    placeDatePattern(entry.root, facts);
    const fill = tokens.of(answer(facts, "text-field-compose-disabled", (one) => one.colors.disabledContainer));
    part(entry.root, "container").when.push({ if: ["disabled", `!${OUTLINED}`], style: { background: fill } });
    for (const [variant, id] of [[`!${OUTLINED}`, "text-field-compose"], [OUTLINED, "text-field.outlined-compose"]]) {
      for (const [state, name] of [["!disabled", "unfocusedPlaceholder"], ["focused", "focusedPlaceholder"], ["disabled", "disabledPlaceholder"]]) {
        const color = tokens.of(answer(facts, id, (one) => one.colors[name]));
        for (const placeholder of placeholders(entry.root)) placeholder.when.push({ if: [variant, state], style: { color } });
      }
    }
    placeAffixes(entry.root);
  });
}
