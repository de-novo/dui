import { android } from "../../../adapters/native-map/rust.mts";
// Toolbars, the navigation drawer, sheets and the rows of a list.
import { beforeActions, barGround, barShadow, buttonInCut, cutFor, cutGlyph } from "./bar-cut.mjs";
import { chosen } from "./panes.mjs";
const { agrees, extend, part, rule } = android.material;

/// A bar below a page has a button at its start and then its actions, each as wide as a finger.
function bottomParts(root, facts) {
  const id = "toolbar.bottom";
  const button = facts.view(id, "AppCompatImageButton");
  const actions = facts.view(id, "ActionMenuView");
  agrees(root.style.paddingStart, button.x, "the start of the bar");
  agrees(button.x + button.width, actions.x, "the actions follow the button");
  const row = { alignItems: "center" };
  root.parts.unshift(
    {
      name: "leading",
      only: ["slot:leading"],
      style: { ...row, justifyContent: "center", minWidth: button.width },
      slot: "leading",
    },
    { name: "actions", only: ["slot:actions"], style: row, slot: "actions" },
  );
}

/// `BottomAppBar.Legacy` paints a shadow of its own, has its actions at its end, and a cut around a
/// button with corners, whose middle stands 12dp over the edge of the bar.
const LEGACY = "variant:bottom-legacy";
const CUT = cutFor({ size: 56, corner: 16, room: 6, edge: 4, lift: 12 });
export const barCut = cutGlyph(CUT);
function legacyBar(root, facts) {
  const id = "toolbar.bottom-legacy";
  const button = facts.view(id, "AppCompatImageButton");
  const paint = facts.paint(id, "fill", "$surfaceContainer");
  root.when.push(rule([LEGACY], { minHeight: facts.size(id).height, paddingX: 0, background: "#00000000" }));
  part(root, "leading").when = [rule([LEGACY], { minWidth: button.width })];
  part(root, "items").when.push(rule([LEGACY], { grow: 0 }));
  const at = root.parts.findIndex(({ name }) => name === "actions");
  root.parts.splice(at, 0, beforeActions([LEGACY]));
  root.parts.unshift(barShadow({ reach: 2.5, down: 1 }, CUT, [LEGACY]), ...barGround(paint, [], CUT, "barCut", [LEGACY]));
  root.parts.push(buttonInCut(CUT, [LEGACY]));
}

/// The newer bar holds a floating button near its end, which has no shadow there.
function embedded(root, facts) {
  const id = "toolbar.bottom-button";
  const [bar, page, button] = [facts.view(id, "BottomAppBar"), facts.size(id), facts.view(id, "FloatingActionButton")];
  root.parts.push({
    name: "floating-button",
    only: ["slot:floating-button", `!${LEGACY}`],
    style: { position: "absolute", top: button.y - bar.y, right: page.width - button.x - button.width },
    slot: "floating-button",
  });
}

/// The app bar at the bottom of `material3` with its parts, and the two toolbars.
export function toolbar({ base, facts }) {
  return extend(base.toolbar, ({ root }) => {
    const [docked, floating] = ["toolbar.docked", "toolbar.floating"];
    const [bar, items] = [facts.size(docked), facts.view(docked, "LinearLayout")];
    const inner = facts.view(floating, "LinearLayout");
    const plain = facts.paint(docked, "fill", "$surfaceContainer");
    const vibrant = facts.paint(`${docked}-vibrant`, "fill", "$primaryContainer");
    root.when = [
      ...(root.when ?? []),
      rule(["variant:docked|docked-vibrant"], { minHeight: bar.height, paddingX: items.x }),
      rule(["variant:floating|floating-vibrant|floating-vertical|floating-vertical-vibrant"], {
        minHeight: facts.size(floating).height,
        minWidth: facts.size("toolbar.floating-vertical").width,
        width: "fit",
        padding: agrees(inner.x, inner.y, "the room in a floating toolbar"),
        borderRadius: 9999,
      }),
      rule(["variant:docked|floating|floating-vertical"], { background: plain }),
      rule(["variant:docked-vibrant|floating-vibrant|floating-vertical-vibrant"], {
        background: vibrant,
        color: "$onPrimaryContainer",
      }),
    ];
    bottomParts(root, facts);
    (part(root, "items").when ??= []).push(
      rule(["variant:floating-vertical|floating-vertical-vibrant"], { direction: "column" }),
    );
    legacyBar(root, facts);
    embedded(root, facts);
  });
}

/// The drawer of a page has corners at its open side; one that stays has none.
export function navigationDrawer({ base, facts }) {
  return extend(base["navigation-drawer"], ({ root }) => {
    const item = facts.view("navigation-drawer", "NavigationMenuItemView");
    const { padding, ...style } = root.style;
    const { start } = facts.run("navigation-drawer.permanent", "chosen", "$secondaryContainer");
    root.style = {
      ...style,
      paddingX: padding,
      paddingY: agrees(item.y, start, "the first place"),
      elevation: facts.node("navigation-drawer", "NavigationView").elevation,
    };
    root.when.find((one) => one.if.includes("variant:permanent|standard")).style = {
      background: facts.paint("navigation-drawer.permanent", "fill", "$surfaceContainerLow"),
      borderRadius: 0,
      elevation: 0,
    };
  });
}

export function navigationDrawerItem({ base, facts }) {
  return extend(base["navigation-drawer-item"], ({ root }) => {
    root.style.height = facts.view("navigation-drawer", "NavigationMenuItemView").height;
    chosen(root, facts, "navigation-drawer");
  });
}

export function bottomSheet({ base, facts }) {
  return extend(base["bottom-sheet"], ({ root }) => {
    const [handle, grip] = [
      facts.view("bottom-sheet", "BottomSheetDragHandleView"),
      facts.drawable("bottom-sheet", "BottomSheetDragHandleView", "image"),
    ];
    const { paddingY: _, ...style } = part(root, "handle").style;
    part(root, "handle").style = {
      ...style,
      alignItems: "start",
      height: handle.height,
      paddingTop: grip.y,
    };
    part(root, "grip").style.background = "$onSurfaceVariant";
  });
}

const CORNERS = ["TopLeft", "TopRight", "BottomRight", "BottomLeft"].map(
  (name) => `border${name}Radius`,
);
const corners = (...radii) => Object.fromEntries(CORNERS.map((name, at) => [name, radii[at]]));

/// A row is as high as its texts and 10dp around them. Rows apart from each other have small
/// corners where they face one another; a touched or chosen row has the large ones all around.
export function listRow({ base, facts }) {
  return extend(base["list-row"], ({ root }) => {
    const words = facts.view("list-row", "LinearLayout");
    const [small, large] = ["", "-selected"].map((state) =>
      facts.corner(`list-row.segmented${state}`),
    );
    root.style = {
      ...root.style,
      background: facts.paint("list-row", "fill", "#00000000"),
      minHeight: 0,
      paddingX: words.x,
      paddingY: words.y,
      borderRadius: large,
    };
    root.when = [
      rule(["variant:segmented"], {
        background: facts.paint("list-row.segmented", "fill", "$surface"),
        ...corners(small, small, small, small),
      }),
      rule(["variant:segmented", "first", "!last"], corners(large, large, small, small)),
      rule(["variant:segmented", "last", "!first"], corners(small, small, large, large)),
      ...[["first", "last"], ["selected"], ["pressed"], ["focused"], ["hovered"]].map((states) =>
        rule(["variant:segmented", ...states], corners(large, large, large, large)),
      ),
      rule(["selected"], {
        background: facts.paint("list-row-selected", "fill", "$secondaryContainer"),
      }),
      rule(["disabled"], { color: "$onSurface/0.38" }),
      rule(["hovered"], {
        elevation: facts.node("list-row-hovered", "ListItemCardView").elevation,
        // The card is a `MaterialShapeDrawable`, whose outline is opaque even where it is clear.
        elevationUnderBox: "band",
      }),
    ];
    for (const name of ["hover", "press", "focus"]) part(root, name).style.borderRadius = "inherit";
    for (const name of ["overline", "supporting-text"])
      (part(root, name).when ??= []).push(rule(["disabled"], { color: "$onSurface/0.38" }));
  });
}
