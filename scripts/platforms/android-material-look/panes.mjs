import { android } from "../../../adapters/native-map/rust.mts";
// Bars, tabs, menus and what stands over a page.
import { withOwnView } from "./menu-actions.mjs";
const { OWN_VIEW, agrees, extend, part, restyle, rule } = android.material;
import { MARGIN, withInsets } from "./toolbar-insets.mjs";

/// Columns of one width, whatever they hold.
const COLUMNS = {
  display: "grid",
  gridAutoFlow: "column",
  gridAutoColumns: { kind: "tracks", tracks: [{ fr: 1 }] },
};

/// The font of a chosen destination is bolder.
export function chosen(root, facts, id) {
  const label = part(root, "label");
  (label.when ??= []).push(rule(["selected"], { fontWeight: facts.label(id).font.weight }));
  return label;
}

export function tabBar({ base }) {
  return extend(base["tab-bar"], ({ root }) => {
    const { gap: _, ...style } = root.style;
    root.style = { ...style, ...COLUMNS };
  });
}

export function tabBarItem({ base, facts }) {
  return extend(base["tab-bar-item"], ({ root }) => {
    const label = chosen(root, facts, "tab-bar");
    label.style = {
      ...label.style,
      lineHeight: facts.view("tab-bar", "MaterialTextView").height,
      fontExtentPadding: "none",
      ...OWN_VIEW,
    };
  });
}

export function navigationRail({ base, facts }) {
  return extend(base["navigation-rail"], ({ root }) => {
    root.style.paddingY = facts.view("navigation-rail", "NavigationRailMenuView").y;
    delete part(root, "items").style.gap;
  });
}

export function navigationRailItem({ base, facts }) {
  return extend(base["navigation-rail-item"], ({ root }) => {
    const [item, mark] = [
      facts.view("navigation-rail", "NavigationRailItemView"),
      facts.view("navigation-rail", "View"),
    ];
    root.style = {
      ...root.style,
      height: item.height,
      paddingTop: mark.y - item.y,
    };
    chosen(root, facts, "navigation-rail");
    restyle(root, ["label"], OWN_VIEW);
  });
}

/// The strip draws its line at the bottom, below the mark of the chosen tab.
export function tabStrip({ base }) {
  return extend(base["tab-strip"], ({ root }) => {
    const [tabs, line] = [part(root, "tabs"), part(root, "divider")];
    tabs.style = { ...tabs.style, ...COLUMNS };
    line.style = {
      ...line.style,
      position: "absolute",
      left: 0,
      right: 0,
      bottom: 0,
    };
    root.parts = [line, tabs];
  });
}

export function tab({ base, facts }) {
  return extend(base.tab, ({ root }) => {
    const [icon, label] = [
      facts.drawable("tab-strip-icons", "AppCompatImageView", "image"),
      facts.label("tab-strip-icons").frame,
    ];
    root.when.find((one) => one.if.includes("slot:icon")).style.height =
      facts.size("tab-strip-icons").height;
    restyle(root, ["label", "content"], OWN_VIEW);
    part(root, "stack").style.gap = label.y - icon.y - icon.height;
    const side = facts.run("tab-strip", "row", "$primary").start - facts.label("tab-strip").frame.x;
    for (const edge of ["left", "right"])
      part(root, "indicator").style[edge] = agrees(2.5, side, "the start of the mark");
  });
}

export function navigationBar({ base, facts }) {
  const bar = extend(base["navigation-bar"], ({ root }) => {
    const title = part(root, "title");
    const alone = facts.label("navigation-bar").frame.x;
    const words = {
      ...title,
      name: "titles",
      style: {
        ...title.style,
        direction: "column",
        paddingStart: alone - root.style.paddingX,
      },
    };
    delete words.type;
    delete words.slot;
    const centred = words.when.find((one) => one.if.includes("variant:centered"));
    Object.assign(centred.style, { alignItems: "center" });
    delete centred.style.justifyContent;
    words.only = ["slot:title|subtitle"];
    words.parts = [
      { name: "title", type: "titleLarge", slot: "title" },
      {
        name: "subtitle",
        type: "titleMedium",
        style: {
          color: facts.textColor("navigation-bar-subtitle", "$onSurface", 1),
        },
        slot: "subtitle",
      },
    ];
    root.parts = root.parts.map((one) => (one === title ? words : one));
    withOwnView(root);
    // A menu goes up to the end of the bar.
    const menu = facts.view("navigation-bar-actions", "ActionMenuView");
    root.when.push(rule(["slot:actions"], { paddingEnd: facts.size("navigation-bar-actions").width - menu.x - menu.width }));
  });
  // `Widget.AppCompat.Toolbar.Button.Navigation` is 56dp wide.
  const button = 56;
  const title = facts.label("navigation-bar-leading").frame.x;
  agrees(button + MARGIN, title, "the title stands behind the button");
  return withInsets(bar, { titles: "titles", property: "paddingStart", lead: bar.root.style.paddingX + part(bar.root, "leading").style.minWidth, button, navigation: 0 });
}

export function menuItem({ base, facts }) {
  return extend(base["menu-item"], ({ root }) => {
    root.style.paddingX = facts.label("menu-item").frame.x;
    for (const name of ["label", "content"]) part(root, name).type = "bodyLarge";
    const LAYERS = { hover: "$rowHovered", press: "$rowPressed", focus: "$rowFocused" };
    for (const [name, color] of Object.entries(LAYERS)) part(root, name).style.background = color;
  });
}

/// The menu paints its box to its own edge; the items keep the look of a list.
export function snackBar({ base, facts }) {
  return extend(base["snack-bar"], ({ root }) => {
    root.style.minHeight = facts.size("snack-bar").height;
    root.when.push(
      rule(["slot:action"], {
        minHeight: facts.size("snack-bar-action").height,
      }),
    );
  });
}

/// The text is at least 48dp high, and the buttons bring the room around them.
export function alertDialog({ base, facts }) {
  return extend(base["alert-dialog"], ({ root }) => {
    const id = "alert-dialog";
    const [size, title, words, button] = [
      facts.size(id),
      facts.label(id).frame,
      facts.view(id, "FrameLayout", 1),
      facts.view(id, "MaterialButton", 1),
    ];
    const { padding, ...style } = root.style;
    root.style = {
      ...style,
      paddingX: agrees(padding, title.x, "the side of the dialog"),
      paddingTop: title.y,
      paddingBottom: size.height - button.y - button.height,
    };
    delete part(root, "title").style.paddingBottom;
    part(root, "text").style = { minHeight: words.height };
    part(root, "actions").style.paddingTop = button.y - words.y - words.height;
  });
}

/// The digits themselves stand in the middle of the mark, not the line they are written on.
export function badge({ base }) {
  return extend(base.badge, ({ root }) => {
    for (const name of ["label", "content"])
      part(root, name).style = {
        ...part(root, name).style,
        fontExtentPadding: "none",
        lineHeight: 11,
        paddingTop: 1,
      };
  });
}

/// The framework draws it for `View.setTooltipText`, in the colors of the library's theme.
export function tooltip({ views, facts }) {
  const entry = extend(views.tooltip, () => {});
  for (const name of ["text", "content"])
    Object.assign(part(entry.root, name), {
      type: "bodySmall",
      style: { letterSpacing: facts.label("tooltip").font.letterSpacing ?? 0 },
    });
  facts.paint("tooltip", "fill", "$tooltip");
  return entry;
}
