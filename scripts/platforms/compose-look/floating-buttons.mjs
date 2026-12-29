import { android } from "../../../adapters/native-map/rust.mts";
const { answer, extend, followContent, frame, part, size, typeOf } = android.compose;
// The floating action buttons of the `compose` look: every size, the ones of a floating
// toolbar, the one that toggles a menu, and the menu. Each size takes the paddings, the gap,
// the corner and the text style of the button the host laid out.

const FAB = "floating-action-button";
const ICONS = ["small", "medium", "large"];
const EXTENDED = ["small-extended", "medium-extended", "large-extended"];

/// The rule of a size that shows an icon alone.
function icon(facts, name) {
  const id = `${FAB}-compose-${name}`;
  const { frame: room, ownFrame = room } = facts.cases[id].geometry;
  return { if: [`size:${name}`], style: { height: ownFrame.height, minWidth: ownFrame.width, borderRadius: size(facts, id, (one) => one.corner) } };
}

/// The rule of a size with a text beside its icon.
function extended(base, facts, name) {
  const id = `${FAB}-compose-${name}`;
  const { width, height } = facts.cases[id].geometry.frame;
  const mark = frame(facts, id, "block");
  const { frame: text } = typeOf(base, facts, id);
  const style = {
    height,
    minWidth: height,
    paddingStart: mark.x,
    gap: text.x - mark.x - mark.width,
    paddingEnd: width - text.x - text.width,
    borderRadius: size(facts, id, (one) => one.corner),
  };
  return { if: [`size:${name}`], style };
}

/// The text of a size with a text.
function label(base, facts, name) {
  const { type, style } = typeOf(base, facts, `${FAB}-compose-${name}`);
  return { if: [`size:${name}`], type, style };
}

/// The colors of a button that belongs to a floating toolbar. It fills the room it is given:
/// a toolbar gives it more while it is collapsed.
function ofToolbar(facts, tokens, variant) {
  const color = (name) => tokens.of(answer(facts, `${FAB}.${variant}-compose`, (one) => one.colors[name]));
  return { if: [`variant:${variant}`], style: { width: "fill", height: "fill", background: color("container"), color: color("content") } };
}

/// The button that opens a menu: its corner and its colors at both ends of the animation.
function toggle(facts, tokens) {
  const id = `${FAB}.toggle-compose`;
  const color = (name) => tokens.of(answer(facts, id, (one) => one.colors[name]));
  const end = (name) => ({ square: size(facts, id, (one) => one.size[name]), borderRadius: size(facts, id, (one) => one.corner[name]) });
  return [
    { if: ["variant:toggle", "!selected"], style: { ...end("unchecked"), background: color("container"), color: color("icon") } },
    { if: ["variant:toggle", "selected"], style: { ...end("checked"), background: color("checkedContainer"), color: color("checkedIcon") } },
  ];
}

export function floatingButton(entry, facts, tokens, base) {
  return extend(entry, ({ root }) => {
    root.when.push(
      ...ICONS.map((name) => icon(facts, name)),
      ...EXTENDED.map((name) => extended(base, facts, name)),
      ...["standard", "vibrant"].map((variant) => ofToolbar(facts, tokens, variant)),
      ...toggle(facts, tokens),
    );
    followContent(root);
    part(root, "label").when = EXTENDED.map((name) => label(base, facts, name));
    // An icon keeps the size the app gives it: the larger buttons only recommend one, and an
    // app animates the icon of a menu's button.
    for (const name of ["icon", "content"]) {
      part(root, name).when = ["size:medium|large|medium-extended|large-extended", "variant:toggle"].map((which) => ({ if: [which], style: { square: "fit" } }));
    }
  });
}

const MENU = "floating-action-button-menu-compose-expanded";

/// The items over the button, shown while the menu is expanded, aligned to its end
/// or to the side the app names.
export function floatingMenu(_, facts) {
  const { width, height } = facts.cases[MENU].geometry.frame;
  const [first, second, button] = ["itemReply", "itemForward", "button"].map((name) => frame(facts, MENU, name));
  const column = { direction: "column", alignItems: "end" };
  const sides = ["start", "center"].map((side) => ({ if: [`variant:${side}`], style: { alignItems: side } }));
  return {
    source: "measured",
    root: {
      name: "column",
      style: { ...column, gap: button.y - second.y - second.height, paddingX: width - button.x - button.width, paddingBottom: height - button.y - button.height },
      when: sides,
      parts: [
        { name: "items", only: ["expanded"], style: { ...column, gap: second.y - first.y - first.height }, when: sides, slot: "content" },
        { name: "hidden", only: ["!expanded"], style: { display: "none" }, slot: "content" },
        { name: "button", slot: "button" },
      ],
    },
  };
}

/// One action of the menu.
export function floatingMenuItem(_, facts, tokens, base) {
  const item = frame(facts, MENU, "itemReply");
  const mark = frame(facts, MENU, "blockReply");
  const { type, frame: text, style: spacing } = typeOf(base, facts, MENU);
  return {
    source: "measured",
    root: {
      name: "container",
      style: {
        alignItems: "center",
        height: item.height,
        paddingStart: mark.x - item.x,
        gap: text.x - mark.x - mark.width,
        paddingEnd: item.x + item.width - text.x - text.width,
        borderRadius: 9999,
        background: tokens.of(answer(facts, `${FAB}.toggle-compose`, (one) => one.colors.container)),
        color: tokens.of(answer(facts, `${FAB}.toggle-compose`, (one) => one.colors.icon)),
      },
      parts: [
        { name: "icon", style: { square: mark.width }, slot: "icon" },
        { name: "label", type, style: { ...spacing, whiteSpace: "nowrap" }, slot: "label" },
        { name: "content", type, style: { ...spacing, alignItems: "center" }, slot: "content" },
      ],
    },
  };
}
