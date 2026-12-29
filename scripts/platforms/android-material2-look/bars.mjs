import { android } from "../../../adapters/native-map/rust.mts";
// Bars at the edges of a page, tabs and the drawer.
import { barGround, beforeActions, barShadow, buttonInCut, cutFor, cutGlyph } from "../android-material-look/bar-cut.mjs";
import { withOwnView } from "../android-material-look/menu-actions.mjs";
import { withInsets } from "../android-material-look/toolbar-insets.mjs";
const { ON_SURFACE, OWN_VIEW, extend, icon, layers, part, recolored, rule, text } = android.older;

/// Columns of one width, whatever they hold.
const COLUMNS = {
  display: "grid",
  gridAutoFlow: "column",
  gridAutoColumns: { kind: "tracks", tracks: [{ fr: 1 }] },
};
const items = (style) => ({
  name: "item",
  repeat: "slot:content",
  slot: "item",
  style: { grow: 1, shrink: 1, minWidth: 0, ...style },
});

/// How opaque the ripple of a bar is on its ground: a pressed place less than one with the focus.
const QUIET = { ...ON_SURFACE, pressed: 0.08 };
/// The same on a bar in the accent color.
const COLORED = { hovered: 0.08, pressed: 0.16, focused: 0.24 };
/// When a bar is in the accent color: always, or outside the dark alone. In the dark a
/// `primary-surface` bar is a plain one.
const ACCENTED = [["variant:primary"], ["variant:primary-surface", "!scheme:dark"]];
const accented = (style, ...states) => ACCENTED.map((when) => rule([...when, ...states], style));

/// Bars have no color of their own; what stands around them gives it.
export function navigationBar({ newer, facts }) {
  const alone = facts.label("navigation-bar").frame.x;
  const back = facts.view("navigation-bar-leading", "AppCompatImageButton");
  const base = extend(newer["navigation-bar"], ({ root }) => {
    const bar = facts.size("navigation-bar");
    root.style = {
      alignItems: "center",
      minHeight: bar.height,
      width: "fill",
      color: facts.textColor("navigation-bar", "$textPrimary"),
    };
    const colored = "navigation-bar.primary-subtitle";
    facts.textColor(colored, "$onPrimary");
    root.when = [
      rule(["variant:surface|primary-surface"], {
        background: facts.paint("navigation-bar.surface-subtitle", "fill", "$surface"),
        color: facts.textColor("navigation-bar.surface-subtitle", "$onSurface/0.87"),
      }),
      ...accented({
        background: "$primary",
        color: "$onPrimary",
        elevation: facts.elevation(colored),
      }),
    ];
    part(root, "leading").style = {
      ...part(root, "leading").style,
      minWidth: back.width,
      height: back.height,
    };
    const titles = part(root, "titles");
    titles.style.paddingStart = alone;
    titles.when = [
      rule(["variant:centered"], { alignItems: "center" }),
    ];
    withOwnView(root);
    const subtitle = part(root, "subtitle");
    subtitle.style.color = facts.textColor("navigation-bar-subtitle", "$textSecondary", 1);
    (subtitle.when ??= []).push(
      rule(["variant:surface|primary-surface"], {
        color: facts.textColor("navigation-bar.surface-subtitle", "$onSurface/0.6", 1),
      }),
      ...accented({ color: facts.textColor(colored, "$onPrimary/0.6", 1) }),
    );
    const actions = part(root, "actions");
    actions.style.color = "$textSecondary";
    (actions.when ??= []).push(...accented({ color: "$onPrimary" }));
  });
  const navigation = facts.label("navigation-bar-leading").frame.x;
  return withInsets(base, { titles: "titles", property: "paddingStart", lead: back.width, navigation });
}

export const tabBar = ({ facts }) => ({
  root: {
    name: "bar",
    style: {
      height: facts.size("tab-bar").height,
      width: "fill",
      background: "$bar",
      elevation: facts.elevation("tab-bar"),
      ...COLUMNS,
    },
    when: [...accented({ background: facts.paint("tab-bar.primary", "fill", "$primary") })],
    parts: [items({ justifyContent: "center" })],
  },
});

/// The layers of a place: in the accent color once it is chosen, and in the color that stands on
/// a bar in the accent color.
function tinted(states) {
  for (const when of ACCENTED) recolored(states, when, "$onPrimary", COLORED);
  for (const one of states)
    one.when.unshift(
      rule(["selected"], { background: one.style.background.replace("onSurface", "primary") }),
    );
  return states;
}

/// A place of a bar: its picture over its name, both in the accent color once it is chosen.
function place(facts, id, { view, top, gap, line, width }) {
  const [plain, chosen] = [facts.textColor(id, "$onSurface/0.6", 1), facts.textColor(id, "$primary")];
  const label = text("label", "bodySmall", { ...line, ...OWN_VIEW });
  label.when = [rule(["selected"], { fontWeight: facts.label(id).font.weight })];
  const colored = `${id}.primary`;
  const [quiet, current] = [
    facts.textColor(colored, "$onPrimary/0.6", 1),
    facts.textColor(colored, "$onPrimary"),
  ];
  const states = tinted(layers("$onSurface", QUIET, { borderRadius: 0 }));
  return {
    root: {
      name: "item",
      style: {
        direction: "column",
        alignItems: "center",
        height: view.height,
        width,
        paddingTop: top,
        gap,
        color: plain,
      },
      when: [
        rule(["selected"], { color: chosen }),
        ...accented({ color: quiet }),
        ...accented({ color: current }, "selected"),
        rule(["disabled"], { color: "$onSurface/0.38" }),
      ],
      parts: [...states, icon(24), icon(24, "content"), label],
    },
  };
}

export function tabBarItem({ facts }) {
  const [view, picture, label] = [
    facts.view("tab-bar", "BottomNavigationItemView"),
    facts.view("tab-bar", "AppCompatImageView"),
    facts.view("tab-bar", "MaterialTextView"),
  ];
  return place(facts, "tab-bar", {
    view,
    top: picture.y,
    gap: label.y - picture.y - picture.height,
    line: { lineHeight: label.height, fontExtentPadding: "none" },
  });
}

export const navigationRail = ({ facts }) => ({
  root: {
    name: "rail",
    style: {
      direction: "column",
      alignItems: "center",
      width: facts.size("navigation-rail").width,
      height: "fill",
      background: "$bar",
      elevation: facts.elevation("navigation-rail"),
      paddingY: facts.view("navigation-rail", "NavigationRailMenuView").y,
    },
    when: [
      ...accented({ background: facts.paint("navigation-rail.primary", "fill", "$primary") }),
    ],
    parts: [
      { name: "header", slot: "header" },
      { name: "items", style: { direction: "column", alignItems: "stretch", width: "fill" }, slot: "content" },
    ],
  },
});

export function navigationRailItem({ facts }) {
  const [view, picture, label] = [
    facts.view("navigation-rail", "NavigationRailItemView"),
    facts.view("navigation-rail", "AppCompatImageView"),
    facts.view("navigation-rail", "MaterialTextView"),
  ];
  return place(facts, "navigation-rail", {
    view,
    top: picture.y - view.y,
    gap: label.y - picture.y - picture.height,
    line: {},
    width: view.width,
  });
}

/// The drawer of a page stands high over it; one that stays beside it has no shadow.
export const navigationDrawer = ({ facts }) => ({
  root: {
    name: "drawer",
    style: {
      direction: "column",
      width: 280,
      height: "fill",
      background: "$sheet",
      color: facts.textColor("navigation-drawer.permanent", "$onSurface", 1),
      paddingY: facts.view("navigation-drawer.permanent", "NavigationMenuItemView").y,
      elevation: facts.elevation("navigation-drawer.permanent"),
    },
    when: [rule(["variant:permanent|standard"], { elevation: 0 })],
    parts: [
      { name: "headline", type: "titleSmall", style: { paddingX: 16, paddingY: 12 }, slot: "title" },
      { name: "items", style: { direction: "column" }, slot: "content" },
    ],
  },
});

/// The ground of the chosen place stands apart from the edges of its row.
export function navigationDrawerItem({ facts }) {
  const id = "navigation-drawer.permanent";
  const [row, words] = [facts.view(id, "NavigationMenuItemView"), facts.label(id)];
  const { start, length } = {
    start: facts.probe(id, "chosen")[1][0] - row.y,
    length: facts.probe(id, "chosen")[1][1],
  };
  facts.paint(id, "chosen.1.2", "$primary/0.12 over $sheet");
  const side = facts.probe(id, "row")[1][0];
  const ground = { left: side, right: side, top: start, height: length, borderRadius: 4 };
  const states = layers("$onSurface", QUIET, ground);
  for (const one of states) delete one.style.inset;
  const label = text("label", "titleSmall", { grow: 1 });
  label.when = [rule(["selected"], { fontWeight: words.font.weight })];
  return {
    root: {
      name: "item",
      style: {
        alignItems: "center",
        height: row.height,
        width: "fill",
        paddingX: facts.view(id, "AppCompatCheckedTextView").x,
        gap: 14,
      },
      when: [
        rule(["selected"], { color: facts.textColor(id, "$primary") }),
        rule(["disabled"], { color: "$onSurface/0.38" }),
      ],
      parts: [
        {
          name: "ground",
          only: ["selected"],
          style: { position: "absolute", ...ground, background: "$primary/0.12" },
        },
        ...states.map((one) => ({ ...one, style: { position: "absolute", ...one.style } })),
        icon(24),
        label,
        text("content", "titleSmall", { grow: 1 }),
        { name: "badge", type: "titleSmall", slot: "badge" },
      ],
    },
  };
}

/// A colored strip has the accent color as its ground.
export const tabStrip = () => ({
  root: {
    name: "strip",
    style: { width: "fill", background: "$surface", ...COLUMNS },
    when: [...accented({ background: "$primary" })],
    parts: [items({ direction: "column" })],
  },
});

export function tab({ facts }) {
  const [picture, label] = [
    facts.drawable("tab-strip-icons", "AppCompatImageView", "image"),
    facts.label("tab-strip-icons").frame,
  ];
  const states = tinted(layers("$onSurface", QUIET, { borderRadius: 0 }));
  const { start, length } = {
    start: facts.probe("tab-strip", "column")[1][0],
    length: facts.probe("tab-strip", "column")[1][1],
  };
  if (start + length !== facts.size("tab-strip").height) throw new Error("the mark is not below");
  return {
    root: {
      name: "container",
      type: "labelLarge",
      style: {
        direction: "column",
        alignItems: "center",
        justifyContent: "center",
        height: facts.size("tab-strip").height,
        width: "fill",
        paddingX: 12,
        gap: label.y - picture.y - picture.height,
        color: facts.textColor("tab-strip", "$onSurface/0.6", 1),
      },
      when: [
        rule(["slot:icon", "slot:label"], { height: facts.size("tab-strip-icons").height }),
        rule(["selected"], { color: facts.textColor("tab-strip", "$primary") }),
        ...accented({ color: facts.textColor("tab-strip.primary", "$onPrimary/0.6", 1) }),
        ...accented({ color: facts.textColor("tab-strip.primary", "$onPrimary") }, "selected"),
        rule(["disabled"], { color: "$onSurface/0.38" }),
      ],
      parts: [
        ...states,
        icon(24),
        text("label", "labelLarge", OWN_VIEW),
        text("content", "labelLarge", OWN_VIEW),
        {
          name: "indicator",
          only: ["selected"],
          style: { position: "absolute", bottom: 0, left: 0, right: 0, height: length, background: "$primary" },
          when: [...accented({ background: "$onPrimary" })],
        },
      ],
    },
  };
}

/// The bar below a page stands 8dp over it: how far its own shadow reaches and lies below it.
const BAR_SHADOW = { reach: 6, down: 2 };
/// The cut around a round button, whose middle stands on the edge of the bar.
const CUT = cutFor({ size: 56, room: 5, edge: 8 });
export const barCut = cutGlyph(CUT);
const BARS = "variant:bottom|bottom-primary|bottom-primary-surface";

/// The bar below a page: a button at its start and its actions at its end.
export const toolbar = ({ base, facts }) => {
  const id = "toolbar.bottom";
  const button = facts.view(id, "AppCompatImageButton");
  const style = { alignItems: "center" };
  const accent = facts.paint(`${id}-primary`, "fill", "$primary");
  const colored = "variant:bottom-primary";
  const surface = "variant:bottom-primary-surface";
  return {
    ...base.toolbar,
    root: {
      name: "bar",
      style: { ...style, minHeight: facts.size(id).height, width: "fill", color: "$textSecondary" },
      parts: [
        barShadow(BAR_SHADOW, CUT, [BARS]),
        ...barGround(facts.paint(id, "fill", "$bar"), [[[colored], accent], [[surface, "!scheme:dark"], accent]], CUT, "barCut", []),
        {
          name: "leading",
          only: ["slot:leading"],
          style: { ...style, justifyContent: "center", minWidth: button.width },
          slot: "leading",
        },
        { name: "items", style: { ...style, grow: 1 }, slot: "content" },
        beforeActions(["!slot:content"]),
        { name: "actions", style, slot: "actions" },
        { name: "action", slot: "action" },
        buttonInCut(CUT, []),
      ],
      when: [
        rule([colored], { color: "$onPrimary" }),
        rule([surface, "!scheme:dark"], { color: "$onPrimary" }),
      ],
    },
  };
};
