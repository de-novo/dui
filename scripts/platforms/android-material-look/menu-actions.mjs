import { android } from "../../../adapters/native-map/rust.mts";
// The items of a menu in the bar at the top of a page: an item is an icon or its title, and the
// last button opens the items that have no room. Both designs draw them alike in their own colors.
const { extend, part, rule } = android.material;

const ID = "navigation-bar-actions";
const LAYERS = { hovered: "$rowHovered", focused: "$rowFocused", pressed: "$rowPressed" };

/// A view of the app takes the room that the texts of the bar leave (the toolbar is the platform's
/// own: navigation-bar.toolbar-content of the `android` host).
export function withOwnView(root) {
  part(root, "titles").when.push(rule(["slot:content"], { grow: 0, marginEnd: 4 }));
  Object.assign(part(root, "content"), { only: ["slot:content"], style: { alignItems: "center", grow: 1, shrink: 1, minWidth: 0 } });
}

/// The round highlight in the colors of the design.
function tinted(root) {
  for (const one of part(root, "halo").when) one.style.background = LAYERS[one.if[0]];
}

/// `color`: that of a title, which stands out from the icons beside it. The theme writes titles in
/// capitals (`config_actionMenuItemAllCaps`) and without the letter spacing of a button.
export const toolbarButton = (color) => ({ views, facts }) =>
  extend(views["toolbar-button"], ({ root }) => {
    const titled = facts.view(ID, "ActionMenuItemView", 1);
    root.type = "labelLarge";
    Object.assign(root.style, { minWidth: titled.height, minHeight: titled.height, paddingX: facts.label(ID, 1).frame.x - titled.x });
    delete root.style.color;
    delete part(root, "icon").style.color;
    const label = part(root, "label");
    const { size, letterSpacing = 0 } = facts.label(ID, 1).font;
    label.style = { ...label.style, color: facts.textColor(ID, color, 1), textTransform: "uppercase", letterSpacing: size * letterSpacing };
    label.when = [rule(["variant:primary"], { color: "$onPrimary" }), rule(["variant:primary-surface", "!scheme:dark"], { color: "$onPrimary" })];
    tinted(root);
  });

/// It has the color of the icons beside it, which the bar gives.
export const menuButton = ({ views, facts }) =>
  extend(views["menu-button"], ({ root }) => {
    const frame = facts.view(ID, "OverflowMenuButton");
    Object.assign(root.style, { width: frame.width, height: frame.height, paddingStart: facts.drawable(ID, "OverflowMenuButton", "image").x - frame.x });
    delete root.style.color;
    tinted(root);
  });
