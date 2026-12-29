// The grouped menus of the `compose` look: groups with a container each, in a popup without
// one, and the label over a group.
import { corners } from "./shapes.mjs";
import { android } from "../../../adapters/native-map/rust.mts";
const { answer, extend, frame, part, size, typeOf } = android.compose;

const GROUP = "menu-group-compose";
const PLACES = { "-only": ["first", "last"], "-first": ["first", "!last"], "-middle": ["!first", "!last"], "-last": ["!first", "last"] };

const TEXT = "menu.text-compose";
/// The colors of a text's menu, under a name of their own when Material has none like it.
const textColor = (facts, tokens, part) => tokens.of(answer(facts, TEXT, (one) => one.colors[part]), `textMenu${part[0].toUpperCase()}${part.slice(1)}`);
const onText = (style) => ({ if: ["variant:text"], style });

/// A popup of groups has no container of its own. The menu of a selected text is a container
/// of Compose Foundation, which does not know Material's colors.
export function menu(entry, facts, tokens) {
  const said = (name) => size(facts, TEXT, (one) => one[name]);
  const made = extend(entry, ({ root }) => {
    (root.when ??= []).push(
      { if: ["variant:grouped"], style: { background: "#00000000", elevation: 0, paddingY: 0, borderRadius: 0 } },
      onText({
        minWidth: said("minWidth"), maxWidth: said("maxWidth"), elevation: said("elevation"), borderRadius: said("corner"),
        background: textColor(facts, tokens, "container"), color: textColor(facts, tokens, "text"),
      }),
    );
  });
  (made.open ??= []).push({ if: ["variant:text"], what: "Android takes the colors of the app's platform theme, and draws its own toolbar for a finger" });
  return made;
}

/// The line between the items of a text's menu runs from edge to edge.
export function menuSeparator(entry, facts, tokens) {
  const said = (name) => size(facts, TEXT, (one) => one[name]);
  return extend(entry, ({ root }) => {
    (root.when ??= []).push(onText({ paddingY: said("dividerRoom") }));
    (part(root, "line").when ??= []).push(onText({ height: said("divider"), background: textColor(facts, tokens, "icon") }));
  });
}

export function menuGroup(_, facts, tokens, base) {
  const { minWidth, maxWidth, elevation } = base.controls.menu.root.style;
  const shape = (form) => corners(size(facts, `${GROUP}${form}`, (one) => one.corners.rest));
  return {
    source: "measured",
    root: {
      name: "container",
      style: {
        direction: "column", minWidth, maxWidth, width: "fill", paddingY: frame(facts, `${GROUP}-only`, "label").y, overflow: "hidden", elevation,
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
    const pair = (rest, disabled) => [onText({ color: textColor(facts, tokens, rest) }), { if: ["variant:text", "disabled"], style: { color: textColor(facts, tokens, disabled) } }];
    root.when.push(...pair("text", "disabledText"));
    part(root, "icon").when.push(...pair("icon", "disabledIcon"));
  });
}
