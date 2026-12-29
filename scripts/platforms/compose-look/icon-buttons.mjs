import { android } from "../../../adapters/native-map/rust.mts";
const { answer, extend, opacityOf, part } = android.compose;
// The icon buttons of the `compose` look. A plain one and an outlined one draw in the content
// color around them (`LocalContentColor`), so what lies over the container is drawn in the
// current color too, and what is disabled fades.

const FILLED = ["filled", "tonal"];
const BARE = `!variant:${FILLED.join("|")}`;
const LAYERS = ["hover", "press", "focus"];

/// A circle that fills its box, in the current color.
export const DISC = { viewBox: "0 0 2 2", d: "M1 0A1 1 0 0 1 1 2A1 1 0 0 1 1 0Z", source: "measured" };

/// The opacity of a color written `#rrggbbaa`.
const alpha = (hex) => Math.round((parseInt(hex.slice(7, 9), 16) / 255) * 100) / 100;

export function iconButton(entry, facts, tokens) {
  return extend(entry, ({ root }) => {
    const container = part(root, "container");
    delete container.style.color;
    const color = (variant, name) => tokens.of(answer(facts, `icon-button.${variant}-compose`, (one) => one.colors[name]));
    const faded = alpha(answer(facts, "icon-button-compose", (one) => one.colors.disabledContent).light);
    const { width } = answer(facts, "icon-button.outlined-compose", (one) => one.border).light;
    container.when = [
      ...container.when.filter((rule) => rule.if.includes("selected")),
      { if: [BARE, "disabled"], style: { opacity: faded } },
      ...FILLED.flatMap((variant) => [
        { if: [`variant:${variant}`], style: { background: color(variant, "container"), color: color(variant, "content") } },
        { if: [`variant:${variant}`, "disabled"], style: { background: color(variant, "disabledContainer"), color: color(variant, "disabledContent") } },
      ]),
    ];
    container.parts = container.parts.map((one) =>
      LAYERS.includes(one.name)
        ? { name: one.name, only: one.only, style: { inset: 0, opacity: opacityOf(one) }, glyph: "composeDisc" }
        : one,
    );
    const { square: outer } = container.style;
    container.parts.push({ name: "outline", only: ["variant:outlined"], style: { inset: 0 }, arc: { size: outer, stroke: width, from: 0, to: 1 } });
  });
}
