// The floating toolbars of the `compose` look: a round bar of tools, in a row or a column, and
// the floating action button beside it, which covers the bar while the toolbar is collapsed.
import { bottomBar } from "./app-bars.mjs";
import { android } from "../../../adapters/native-map/rust.mts";
const { answer, extend, frame, size } = android.compose;

const AXES = {
  floating: { along: "width", across: "height", from: "x", direction: "row" },
  "floating-vertical": { along: "height", across: "width", from: "y", direction: "column" },
};
const FLOATING = `variant:${Object.keys(AXES).join("|")}`;

function bar(facts, tokens, variant) {
  const { across, from, direction } = AXES[variant];
  const id = `toolbar.${variant}-compose-expanded`;
  const color = (name) => tokens.of(answer(facts, id, (one) => one.colors[name]));
  const inset = frame(facts, id, "first")[from];
  const layout = { direction, alignItems: "center" };
  return {
    name: variant,
    only: [`variant:${variant}`],
    style: { ...layout, [across]: facts.cases[id].geometry.frame[across], [direction === "row" ? "paddingX" : "paddingY"]: inset, borderRadius: 9999, background: color("container"), color: color("content") },
    when: [
      // With an action button only that button shows while the toolbar is collapsed.
      { if: ["slot:action"], style: { elevation: size(facts, `toolbar.${variant}-compose-fab-expanded`, (one) => one.elevation) } },
      { if: ["slot:action", "!expanded"], style: { visibility: "hidden" } },
    ],
    parts: ["leading", "content", "trailing"].map((slot) => ({
      name: slot,
      style: layout,
      ...(slot === "content" ? {} : { when: [{ if: ["!expanded"], style: { display: "none" } }] }),
      slot,
    })),
  };
}

/// The room of the floating action button. While the toolbar is collapsed it is larger and
/// reaches over the hidden bar.
function beside(facts) {
  const room = (state) => frame(facts, `toolbar.floating-compose-fab${state}`, "fab").width;
  const over = (variant, side) => ({ if: ["!expanded", `variant:${variant}`], style: { square: room(""), [side]: room("-expanded") - room("") } });
  return { name: "beside", only: [FLOATING], style: { square: room("-expanded") }, when: [over("floating", "marginStart"), over("floating-vertical", "marginTop")], slot: "action" };
}

export function toolbar(entry, facts, tokens) {
  return extend(entry, (one) => {
    bottomBar(one.root, facts, tokens);
    const docked = one.root.parts;
    docked.forEach((part) => (part.only = [`!${FLOATING}`, ...(part.only ?? [])]));
    one.root.parts = [...docked, ...Object.keys(AXES).map((variant) => bar(facts, tokens, variant)), beside(facts)];
    const reset = { minHeight: 0, width: "fit", padding: 0, paddingTop: 0, paddingStart: 0, paddingEnd: 0, background: "#00000000" };
    for (const [variant, { along, across, from, direction }] of Object.entries(AXES)) {
      const id = `toolbar.${variant}-compose-fab-expanded`;
      const [second, fab] = [frame(facts, id, "second"), frame(facts, id, "fab")];
      const inset = frame(facts, id, "first")[from];
      const gap = fab[from] - second[from] - second[along] - inset;
      one.root.when ??= [];
      one.root.when.push(
        { if: [`variant:${variant}`], style: { ...reset, direction, alignItems: "center", gap } },
        { if: [`variant:${variant}`, "slot:action"], style: { [across]: facts.cases[id].geometry.frame[across] } },
      );
    }
  });
}
