import { android } from "../../../adapters/native-map/rust.mts";
const { answer, extend, frame, size } = android.compose;
// The search bars of the `compose` look: the bar itself, and the view it expands into, as a
// panel below the bar or over the whole screen.

const id = (variant) => `search-view.${variant}-compose`;

/// The space between the leading icon and the text, where the host drew the text.
function textGap(facts) {
  const icon = frame(facts, "search-field-compose-icon", "leadingIcon");
  return frame(facts, "search-field-compose-icon", "text").x - icon.x - icon.width;
}

/// A collapsed bar: Compose draws no lens of its own, only the icons the app gives. At the top of a
/// page that has scrolled under it, it has another color.
export function searchField(entry, facts, tokens) {
  const scrolled = tokens.of(answer(facts, "navigation-bar.search-compose", (one) => one.colors.scrolledBar));
  return extend(entry, ({ root }) => {
    root.style.gap = textGap(facts);
    // A bar without a text is a little taller, with the placeholder in its middle.
    const { height } = facts.cases["search-field-compose"].geometry.frame;
    root.when = [...(root.when ?? []), { if: ["slot:placeholder", "!slot:text"], style: { height } }, { if: ["is:scrolled=1"], style: { background: scrolled } }];
    // `SearchBarDefaults.ShadowElevation` is zero.
    delete root.style.elevation;
    root.parts = root.parts.filter((one) => one.name !== "lens");
  });
}

/// The view of an expanded bar: the bar, a divider or a gap, and the results.
export function searchView(_, facts, tokens, base) {
  const color = (variant, name) => tokens.of(answer(facts, id(variant), (one) => one.colors[name]));
  const at = (variant, name) => frame(facts, id(variant), name);
  const corner = (name) => size(facts, id("docked"), (one) => one.corners[name]);
  const { root: field } = searchField(base.controls["search-field"], facts, tokens);
  const { view, input } = { view: at("docked", "view"), input: at("docked", "input") };
  const space = at("full-screen", "input").y;
  const contained = at("contained", "input");
  const covering = "variant:full-screen|contained";
  const container = color("docked", "container");
  return {
    source: "measured",
    root: {
      name: "view",
      style: { direction: "column", color: color("docked", "text"), overflow: "hidden", width: view.width },
      when: [
        { if: ["variant:docked"], style: { minHeight: view.height, borderRadius: corner("docked"), background: container } },
        { if: ["variant:docked-gap"], style: { gap: size(facts, id("docked-gap"), (one) => one.gap) } },
        { if: [covering], style: { width: "fill", height: "fill", background: container } },
        { if: ["variant:contained"], style: { background: color("contained", "container") } },
      ],
      parts: [
        { name: "scrim", only: ["variant:docked-gap"], style: { inset: 0, position: "fixed", background: color("docked-gap", "scrim") } },
        {
          name: "bar",
          style: { alignItems: "center", height: input.height, paddingX: field.style.paddingX, gap: field.style.gap },
          when: [
            { if: ["variant:docked-gap"], style: { borderRadius: 9999, background: container } },
            { if: ["variant:full-screen"], style: { marginY: space } },
            { if: ["variant:contained"], style: { marginX: contained.x, marginTop: contained.y, marginBottom: at("contained", "result").y - contained.y - contained.height } },
          ],
          parts: field.parts.filter((one) => one.slot !== "content"),
        },
        { name: "divider", only: ["!variant:docked-gap|contained"], style: { height: at("docked", "result").y - input.height, background: color("docked", "divider") } },
        {
          name: "results",
          type: "bodyLarge",
          style: { direction: "column", overflow: "hidden" },
          when: [{ if: ["variant:docked-gap"], style: { borderRadius: corner("dropdown"), background: container } }],
          slot: "content",
        },
      ],
    },
  };
}
