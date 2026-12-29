import { android } from "../../../adapters/native-map/rust.mts";
const { answer, described, extend, frame, size, styled, typeOf, withVariants } = android.compose;
// What lies over a screen in the `compose` look: the rich tooltip, the scrim and the
// dialogs around a picker.

const RICH = "tooltip.rich-compose";

export function tooltip(entry, facts, tokens, base) {
  const color = (name) => tokens.of(answer(facts, RICH, (one) => one.colors[name]));
  const id = (form) => `${RICH}${form}`;
  // Compose spaces the letters of the supporting text otherwise than `material3`.
  const { type, style: spacing } = typeOf(base, facts, id(""));
  const height = (form) => { const { frame: room, ownFrame = room } = facts.cases[id(form)].geometry; return ownFrame.height; };
  const label = (form, at) => facts.cases[id(form)].parts.labels[at].frame;
  const [alone, title, below, acted] = [label("", 0), label("-title", 0), label("-title", 1), label("-action", 0)];
  const action = frame(facts, id("-action"), "action");
  const under = action.y - acted.y - acted.height;
  // The button keeps its minimum interactive size, half of which lies outside its own frame.
  const extra = facts.cases[id("-action")].geometry.frame.height - height("-action");
  const rich = "variant:rich";
  const { elevation } = base.controls.menu.root.style;
  return extend(entry, ({ root }) => {
    root.parts = root.parts.map((one) => ({ ...one, only: [`!${rich}`] }));
    (root.when ??= []).push({
      if: [rich],
      style: { direction: "column", alignItems: "start", maxWidth: size(facts, RICH, (one) => one.maxWidth), padding: 0, paddingY: 0, paddingX: alone.x, borderRadius: size(facts, RICH, (one) => one.corner), background: color("container"), color: color("content"), elevation },
    });
    const text = (slot) => ({
      name: `rich-${slot}`, only: [rich], type, slot,
      style: { ...spacing, paddingY: alone.y },
      when: [
        { if: ["slot:action"], style: { paddingTop: acted.y, paddingBottom: under } },
        { if: ["slot:title"], style: { paddingTop: below.y - title.y - title.height, paddingBottom: height("-title") - below.y - below.height } },
      ],
    });
    root.parts.push(
      { name: "title", only: [rich], type: "titleSmall", style: { paddingTop: title.y, color: color("title") }, slot: "title" },
      text("text"),
      text("content"),
      { name: "action", only: [rich], style: { minHeight: action.height - extra, color: color("action"), paddingBottom: height("-action") - action.y - (action.height - extra) }, slot: "action" },
    );
  });
}

export function scrim(_, facts, tokens) {
  return { source: "measured", root: { name: "scrim", style: { width: "fill", height: "fill", background: tokens.of(answer(facts, "scrim-compose", (one) => one.colors.container)) } } };
}

const TIME = "variant:time-picker|time-picker-vibrant";
const VIBRANT = "variant:time-picker-vibrant";
const DATE = "variant:date-picker";

/// The dialogs around a time or a date: the picker, and under it both buttons, on whose left a
/// time dialog has the button that changes the way to choose.
export function dialog(entry, facts, tokens, base) {
  const [time, vibrant, date] = ["time-picker-compose-picker", "time-picker-vibrant-compose-input", "date-picker-compose"].map((form) => `dialog.${form}`);
  const color = (id) => tokens.of(answer(facts, id, (one) => one.colors.container));
  const [inside, close] = [time, vibrant].map((id) => frame(facts, id, "block"));
  const title = described(facts, time, (one) => one.text === "Select Time");
  const buttons = facts.cases[time].parts.described.filter((one) => one.role === "Button").map((one) => one.frame);
  const [, dismiss, confirm] = buttons;
  const outer = (id) => facts.cases[id].geometry.frame;
  const label = described(facts, date, (one) => one.text === "OK").frame;
  // The label of a text button stands as far from its end as in the time dialog.
  const ok = described(facts, time, (one) => one.text === "OK");
  const end = outer(date).width - label.x - label.width - (confirm.x + confirm.width - ok.frame.x - ok.frame.width);
  const own = facts.cases[vibrant].parts.described.find((one) => one.role === "Button").frame;
  const apart = own.y - close.y - close.height - (buttons[0].y - inside.y - inside.height);
  const { type, style } = styled(base, title.style);
  const picker = [
    { name: "picker-title", only: ["variant:time-picker"], type, style: { ...style, color: "$onSurface", paddingBottom: inside.y - title.frame.y - title.frame.height }, slot: "title" },
    { name: "picker", style: { direction: "column" }, when: [{ if: [TIME], style: { alignItems: "center" } }], slot: "content" },
    {
      name: "buttons",
      style: { alignItems: "center", gap: confirm.x - dismiss.x - dismiss.width },
      when: [
        // The buttons of a dialog without a title stand further from the picker.
        { if: [VIBRANT], style: { paddingTop: apart } },
        { if: [DATE], style: { paddingEnd: end, paddingBottom: outer(date).height - facts.cases[date].geometry.ownFrame.height } },
      ],
      parts: [{ name: "toggle", slot: "toggle" }, { name: "space", style: { grow: 1 } }, { name: "dismiss", slot: "dismiss" }, { name: "confirm", slot: "confirm" }],
    },
  ];
  const made = withVariants(entry, "time-picker|time-picker-vibrant|date-picker", { minWidth: 0, elevation: 0, overflow: "hidden", background: color(time), color: "$onSurface" }, picker);
  made.root.when.push(
    { if: [TIME], style: { padding: inside.x } },
    { if: [VIBRANT], style: { padding: close.x, background: color(vibrant) } },
    { if: [DATE], style: { width: outer(date).width, background: color(date) } },
  );
  return made;
}
