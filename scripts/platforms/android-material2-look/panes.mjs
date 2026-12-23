// What stands over a page: dialogs, menus, messages, cards, sheets and marks.
import { extend, part, rule, text } from "./shared.mjs";

export const card = ({ facts }) => ({
  root: {
    name: "container",
    style: {
      direction: "column",
      borderRadius: 4,
      background: "$card",
      color: "$onSurface",
      elevation: facts.elevation("card"),
      overflow: "hidden",
    },
    parts: [{ name: "content", style: { direction: "column" }, slot: "content" }],
  },
});

export const divider = ({ base, facts }) =>
  extend(base.divider, ({ root }) => {
    root.style.background = facts.paint("divider", "fill", "$onSurface/0.12");
  });

export const badge = ({ base, facts }) =>
  extend(base.badge, ({ root }) => {
    const { width, height } = facts.size("badge");
    Object.assign(root.style, { minWidth: width, height });
    for (const name of ["label", "content"])
      Object.assign(part(root, name), {
        type: "badge",
        // The letter spacing after the last digit does not count.
        style: {
          whiteSpace: "nowrap",
          fontExtentPadding: "none",
          lineHeight: 11,
          paddingTop: 0.5,
          marginEnd: -0.89,
        },
      });
  });

export const menu = ({ facts }) => ({
  root: {
    name: "container",
    style: {
      direction: "column",
      minWidth: 112,
      maxWidth: 280,
      paddingY: facts.view("menu", "ListMenuItemView").y,
      borderRadius: 4,
      background: "$menu",
      color: "$textPrimary",
      elevation: facts.elevation("menu"),
    },
    parts: [{ name: "items", style: { direction: "column" }, slot: "content" }],
  },
});

export const menuItem = ({ base, facts }) =>
  extend(base["menu-item"], (entry) => {
    const { root } = entry;
    Object.assign(root.style, {
      minHeight: facts.size("menu-item").height,
      paddingX: facts.label("menu-item").frame.x,
      color: facts.textColor("menu-item", "$textPrimary"),
    });
    root.when = [
      rule(["disabled"], { color: facts.textColor("menu-item-disabled", "$textDisabled") }),
    ];
    for (const name of ["label", "content", "shortcut"]) part(root, name).type = "bodyLarge";
    root.parts = root.parts.filter(({ name }) => !["hover", "press", "focus"].includes(name));
    entry.open = ["hovered", "pressed", "focused"].map((state) => ({
      if: [state],
      what: "The highlight of an item was not drawn by the host",
    }));
  });

export const snackBar = ({ facts }) => {
  const [size, led] = [facts.size("snack-bar"), facts.size("snack-bar-action")];
  const { x } = facts.label("snack-bar").frame;
  const words = { grow: 1, shrink: 1, minWidth: 0, paddingY: 14 };
  return {
    root: {
      name: "container",
      style: {
        alignItems: "center",
        minHeight: size.height,
        minWidth: size.width,
        paddingX: x,
        borderRadius: 4,
        background: "$snackBar",
        color: "$onSnackBar/0.87",
        elevation: facts.elevation("snack-bar"),
      },
      when: [rule(["slot:action"], { minHeight: led.height })],
      parts: [
        { name: "text", type: "bodyMedium", slot: "text", style: words },
        { name: "content", type: "bodyMedium", slot: "content", style: words },
        text("action", "labelLarge", {
          color: facts.textColor("snack-bar-action", "$snackBarAction", 1),
          paddingStart: 16,
        }),
      ],
    },
  };
};

/// The title is no larger than the text of a list, and the buttons are as high as their views.
export const alertDialog = ({ facts }) => {
  const id = "alert-dialog";
  const [size, title, words, button] = [
    facts.size(id),
    facts.label(id).frame,
    facts.view(id, "FrameLayout", 1),
    facts.view(id, "MaterialButton", 1),
  ];
  const cancel = facts.view(id, "MaterialButton", 0);
  const side = { paddingX: title.x };
  return {
    root: {
      name: "container",
      style: {
        direction: "column",
        minWidth: 280,
        maxWidth: 560,
        paddingTop: title.y,
        paddingBottom: size.height - button.y - button.height,
        borderRadius: 4,
        background: "$dialog",
        elevation: facts.elevation(id),
      },
      parts: [
        { name: "icon", slot: "icon", style: { square: 24, marginStart: title.x } },
        {
          name: "title",
          type: "bodyLarge",
          slot: "title",
          style: { ...side, color: facts.textColor(id, "$dialogTitle") },
        },
        {
          name: "text",
          type: "bodyMedium",
          slot: "text",
          style: { ...side, minHeight: words.height, color: facts.textColor(id, "$onSurface/0.6", 1) },
        },
        { name: "content", type: "bodyMedium", slot: "content", style: { ...side, direction: "column" } },
        {
          name: "actions",
          slot: "actions",
          style: {
            justifyContent: "end",
            gap: button.x - cancel.x - cancel.width,
            paddingTop: button.y - words.y - words.height,
            paddingEnd: size.width - button.x - button.width,
          },
        },
      ],
    },
  };
};

/// It has no handle, and corners only where the app gives it some.
export const bottomSheet = ({ facts }) => ({
  root: {
    name: "container",
    style: {
      direction: "column",
      width: "fill",
      maxWidth: 640,
      background: facts.paint("bottom-sheet.plain", "fill", "$sheet"),
      elevation: facts.node("bottom-sheet.plain", "FrameLayout").elevation,
    },
    parts: [{ name: "content", style: { direction: "column" }, slot: "content" }],
  },
});

/// The framework draws it, in the colors of the theme.
export const tooltip = ({ views, facts }) =>
  extend(views.tooltip, ({ root }) => {
    for (const name of ["text", "content"])
      Object.assign(part(root, name), {
        type: "bodySmall",
        style: { letterSpacing: facts.label("tooltip").font.letterSpacing ?? 0 },
      });
    root.style.color = facts.textColor("tooltip", "$onTooltip");
    facts.paint("tooltip", "fill", "$tooltip");
  });
