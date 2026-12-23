// The grouped menus of the `compose` look: groups with a container each, in a popup without
// one, and the label over a group.
import { answer, extend, frame, part, size, typeOf } from "./entries.mjs";
import { corners } from "./shapes.mjs";

const GROUP = "menu-group-compose";
const PLACES = { "-only": ["first", "last"], "-first": ["first", "!last"], "-middle": ["!first", "!last"], "-last": ["!first", "last"] };

export function menu(entry) {
  return extend(entry, ({ root }) => {
    (root.when ??= []).push({ if: ["variant:grouped"], style: { background: "#00000000", boxShadow: "none", paddingY: 0, borderRadius: 0 } });
  });
}

export function menuGroup(_, facts, tokens, base) {
  const { minWidth, maxWidth, boxShadow } = base.controls.menu.root.style;
  const shape = (form) => corners(size(facts, `${GROUP}${form}`, (one) => one.corners.rest));
  return {
    source: "measured",
    root: {
      name: "container",
      style: {
        direction: "column", minWidth, maxWidth, width: "fill", paddingY: frame(facts, `${GROUP}-only`, "label").y, overflow: "hidden", boxShadow,
        background: tokens.of(answer(facts, `${GROUP}-only`, (one) => one.colors.container)), color: "$onSurface",
        // A group that does not say its place stands alone.
        ...shape("-only"),
      },
      when: Object.entries(PLACES).slice(1).map(([form, place]) => ({ if: [...place, "has:count"], style: shape(form) })),
      parts: [{ name: "items", style: { direction: "column" }, slot: "content" }],
    },
  };
}

export function menuLabel(_, facts, tokens, base) {
  const id = `${GROUP}-only`;
  const [box, { type, frame: text }] = [frame(facts, id, "label"), typeOf(base, facts, id)];
  return {
    source: "measured",
    root: {
      name: "label", type,
      style: { alignItems: "center", minHeight: box.height, minWidth: box.width, paddingX: text.x, color: "$onSurface" },
      parts: [{ name: "text", slot: "text" }, { name: "content", slot: "content" }],
    },
  };
}

/// A text at the end of an item takes the color of a disabled item too.
export function menuItem(entry, facts, tokens) {
  return extend(entry, ({ root }) => {
    const color = tokens.of(answer(facts, "menu-item-compose", (one) => one.colors.disabledTrailing));
    for (const name of ["icon", "shortcut", "trailing-icon"]) (part(root, name).when ??= []).push({ if: ["disabled"], style: { color } });
  });
}
