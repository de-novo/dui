// The buttons of the `compose` look: common and toggle buttons, a split button and its halves,
// and a group of buttons. Sizes and colors are those the host measured.
import { answer, extend, frame, shadow, size } from "./entries.mjs";
import { followContent, layer, pressedOpacity, stateLayers } from "./state-layers.mjs";

const BUTTONS = { tonal: "button.tonal", elevated: "button.elevated", outlined: "button.outlined", text: "button.text" };
/// A toggle button of a group has the variant `toggle-grouped`: a toggle button with the
/// padding of a common one.
const TOGGLES = { "toggle|toggle-grouped": "button.toggle", "toggle-tonal": "button.toggle-tonal", "toggle-elevated": "button.toggle-elevated", "toggle-outlined": "button.toggle-outlined" };
const TOGGLE = `variant:${Object.keys(TOGGLES).join("|")}`;

/// What `ButtonDefaults` answers for a case: the fill, the content and, if there is one, the
/// border.
function filled(facts, tokens, at) {
  const style = {
    background: tokens.of(answer(facts, at, (one) => one.background)),
    color: tokens.of(answer(facts, at, (one) => one.foreground)),
  };
  if (facts.cases[at].scenes.light.measured.style.side) {
    style.borderColor = tokens.of(answer(facts, at, (one) => one.side.color));
  }
  return style;
}

/// A common button's colors per variant, enabled and disabled. The filled button is the one
/// without a variant.
function common(root, facts, tokens) {
  const variants = [[`!variant:${Object.keys(BUTTONS).join("|")}`, "button"], ...Object.entries(BUTTONS).map(([name, id]) => [`variant:${name}`, id])];
  for (const [variant, id] of variants) {
    for (const disabled of [false, true]) {
      const at = `${id}-compose${disabled ? "-disabled" : ""}`;
      root.when.push({ if: [variant, disabled ? "disabled" : "!disabled"], style: filled(facts, tokens, at) });
    }
  }
}

/// A toggle button: less padding than a common one, a corner that says whether it is selected
/// or pressed, and the colors of the four states.
function toggled(root, facts, tokens, base) {
  const label = facts.cases["button.toggle-compose"].parts.labels[0].frame;
  const corner = (name) => size(facts, "button.toggle-compose", (one) => one.corners[name]);
  root.when.push(
    { if: ["variant:toggle|toggle-tonal|toggle-elevated|toggle-outlined"], style: { paddingX: label.x } },
    { if: [TOGGLE, "selected"], style: { borderRadius: corner("checked") } },
    { if: [TOGGLE, "pressed"], style: { borderRadius: corner("pressed") } },
    { if: ["variant:toggle-elevated", "!disabled"], style: { boxShadow: shadow(base, 1) } },
  );
  for (const [variant, id] of Object.entries(TOGGLES)) {
    for (const [states, name] of [[["!selected", "!disabled"], ""], [["selected", "!disabled"], "checked"], [["disabled"], "disabled"]]) {
      const color = (part) => tokens.of(answer(facts, `${id}-compose`, (one) => one.colors[name ? `${name}${part}` : part.toLowerCase()]));
      root.when.push({ if: [`variant:${variant}`, ...states], style: { background: color("Container"), color: color("Content") } });
    }
  }
  for (const [state, id] of [["!disabled", "button.toggle-outlined-compose"], ["disabled", "button.toggle-outlined-compose-disabled"]]) {
    const { width } = facts.cases[id].scenes.light.measured.style.border;
    // The padding runs from the border's inner edge, as the look's boxes count it.
    const style = { border: width, borderColor: tokens.of(answer(facts, id, (one) => one.border.color)), paddingX: label.x - width };
    root.when.push({ if: ["variant:toggle-outlined", "!selected", state], style });
  }
}

export function button(entry, facts, tokens, base) {
  return extend(entry, ({ root }) => {
    root.style.minWidth = size(facts, "button-compose", (one) => one.minimumSize.width);
    common(root, facts, tokens);
    toggled(root, facts, tokens, base);
    followContent(root);
  });
}

const SPLITS = ["filled", "tonal", "elevated", "outlined"];
/// What both halves of a split button share: a button's height and colors, and the corners
/// `SplitButtonDefaults` answers for the half's place.
function half(kind, facts, tokens, base) {
  const id = `${kind}.filled-compose`;
  const { height } = facts.cases[id].geometry.ownFrame;
  const shape = (name) => ({ borderRadius: size(facts, id, (one) => one.corners[name]) });
  const common = base.controls.button.root;
  const when = SPLITS.flatMap((variant) =>
    [false, true].map((disabled) => ({
      if: [`variant:${variant}`, disabled ? "disabled" : "!disabled"],
      style: filled(facts, tokens, `${kind}.${variant}-compose${disabled ? "-disabled" : ""}`),
    })),
  );
  when.push({ if: ["variant:elevated", "!disabled"], style: { boxShadow: shadow(base, 1) } });
  const root = {
    name: "container",
    type: common.type,
    style: { alignItems: "center", justifyContent: "center", height, minWidth: common.style.minWidth, minInteractiveSize: common.style.minInteractiveSize, ...shape("shape") },
    when,
  };
  root.parts = stateLayers(root, base);
  return { root, shape, border: size(facts, `${kind}.outlined-compose`, (one) => one.side.width) };
}

/// The action's half: round at the start, nearly square at the end, rounder there when pressed.
export function splitLeading(_, facts, tokens, base) {
  const { root, shape, border } = half("split-button-leading", facts, tokens, base);
  const { left, right } = size(facts, "split-button-leading.filled-compose", (one) => one.padding);
  Object.assign(root.style, { paddingStart: left, paddingEnd: right });
  root.when.push(
    { if: ["variant:outlined"], style: { border, paddingStart: left - border, paddingEnd: right - border } },
    { if: ["pressed"], style: shape("pressed") },
  );
  root.parts.push({ name: "content", style: { alignItems: "center" }, slot: "content" });
  return { source: "measured", root };
}

/// The menu's half: the mirror of the action's, and round while its menu is open. Its icon
/// stands off the center, towards the straighter side, by as much as the corners ask for.
export function splitTrailing(_, facts, tokens, base) {
  const { root, shape, border } = half("split-button-trailing", facts, tokens, base);
  const id = "split-button-trailing.filled-compose";
  const room = facts.cases[id].geometry.ownFrame;
  const padding = (state) => {
    const icon = frame(facts, `${id}${state}`, "block");
    return [icon.x, room.width - icon.x - icon.width];
  };
  const inside = (state, edge = 0) => {
    const [start, end] = padding(state);
    return { paddingStart: start - edge, paddingEnd: end - edge };
  };
  Object.assign(root.style, inside(""));
  root.when.push({ if: ["variant:outlined"], style: { border } });
  for (const [conditions, state, name] of [[[], "", "shape"], [["selected"], "-selected", "checked"], [["pressed"], "-pressed", "pressed"]]) {
    root.when.push({ if: ["!variant:outlined", ...conditions], style: { ...inside(state), ...shape(name) } });
    root.when.push({ if: ["variant:outlined", ...conditions], style: { ...inside(state, border), ...shape(name) } });
  }
  // The checked layer covers the minimum interactive size around the half, in its shape.
  const around = (room.height - root.style.minInteractiveSize) / 2;
  const checked = layer(root, "checked", ["selected"], pressedOpacity(base), { inset: [around, 0, around, 0] });
  // A corner of half the height grows with the layer, one of a fixed size does not.
  const round = (radii) => radii.map((radius) => (radius * 2 >= room.height ? root.style.minInteractiveSize / 2 : radius));
  for (const [state, name] of [["!pressed", "checked"], ["pressed", "pressed"]]) checked.when.push({ if: [state], style: { borderRadius: round(shape(name).borderRadius) } });
  checked.when.push({ if: ["variant:outlined"], style: { inset: [around - border, -border, around - border, -border] } });
  root.parts.push(checked, { name: "content", style: { alignItems: "center" }, slot: "content" });
  return { source: "measured", root };
}

/// The two halves side by side, `SplitButtonDefaults.Spacing` apart.
export function splitButton(_, facts) {
  const gap = size(facts, "split-button-compose", (one) => one.spacing);
  const parts = ["leading", "trailing", "content"].map((slot) => ({ name: slot, style: { alignItems: "center", gap }, slot }));
  return { source: "measured", root: { name: "row", style: { alignItems: "center", gap }, parts } };
}

/// Buttons in a row, `ButtonGroupDefaults.HorizontalArrangement` apart.
export function buttonGroup(_, facts) {
  const gap = size(facts, "button-group-compose", (one) => one.spacing);
  return {
    source: "measured",
    open: [{ what: "A pressed button of a group grows while its neighbours shrink" }],
    root: { name: "row", style: { alignItems: "center", gap }, slot: "content" },
  };
}
