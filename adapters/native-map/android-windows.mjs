// Attributes of Android windows. The window draws the background of the status and the
// navigation bar itself, takes its size from the display, and keeps clear of a cutout; the
// system only draws the icons in the bars. The caller gives the facts of the display.
//
// Facts: https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/core/java/com/android/internal/policy/DecorView.java
// (Apache-2.0), and https://developer.android.com/reference/android/R.attr.
import { numberOf } from "./scroll-facts.mjs";

const dp = { unit: "dp" };
const CLEAR = [0, 0, 0, 0];
const BLACK = [0, 0, 0, 255];
/** What the window lays under dark icons on a clear bar: white at 90 percent. */
const LIGHT_SCRIM = [255, 255, 255, 230];
const EDGES = ["left", "top", "right", "bottom"];
const inset = (value, edge) => (value?.[edge] === undefined ? 0 : numberOf(value[edge], edge));
const screenOf = ({ rule, around }) => {
  const size = around(rule.display, "the size of the display");
  return { width: numberOf(size?.width, "width"), height: numberOf(size?.height, "height") };
};
/** A length, or a share of a side of the display. */
const lengthOn = (fact, side) => (fact.unit === "percent" ? (side * fact.value) / 100 : numberOf(fact.value, fact.path));
const windowOf = ({ rule, like }, { width, height }) => ({
  gives: [like(rule.gives.width, width, { ...dp, on: "window" }), like(rule.gives.height, height, { ...dp, on: "window" })],
});

export const androidWindowRules = {
  /** The background that a window draws behind one of the system bars. */
  barBackground({ rule, given, near, facts, around, like }) {
    const color = facts.findLast(({ path }) => path === rule.color)?.value ?? CLEAR;
    const half = () => {
      const [r, g, b] = around(rule.dark, "the dark neutral color of the system");
      return [r, g, b, 128];
    };
    const back = (value) => ({
      gives: [like(rule.gives, value, { on: rule.on })],
      change: (fact) => (fact.path === rule.color ? { ...fact, dropped: true } : fact),
    });
    if (given(rule.translucent) === true) return back(half());
    if ((given("windowDrawsSystemBarBackgrounds") ?? near("windowDrawsSystemBarBackgrounds")) === false) return back(BLACK);
    if (given(rule.contrast) === true && color[3] === 0) return back(given(rule.light) === (rule.lightWhen ?? true) ? LIGHT_SCRIM : half());
    return {};
  },

  /** A line of one dp on the side of the navigation bar that faces the app. */
  barDivider: ({ rule, read, like }) => ({
    gives: [like(rule.gives.color, read.at(-1).value, { on: "navigationBar/divider" }), like(rule.gives.height, 1, { ...dp, on: "navigationBar/divider" })],
  }),

  /** A window that wraps its content has a least width, which depends on how the screen lies. */
  leastWidth({ rule, read, around, like }) {
    const { width, height } = screenOf({ rule, around });
    const least = read.findLast(({ path }) => path.endsWith(width < height ? "Minor" : "Major"));
    return least ? { gives: [like(rule.gives, lengthOn(least, width), { ...dp, on: "window" })] } : {};
  },

  /** A floating window is as large as its content and lies in the middle of the screen. */
  floating({ rule, given, like }) {
    const size = given("windowIsFloating") === true ? "wrap_content" : "match_parent";
    const middle = given("windowIsFloating") === true ? [like(rule.gives.place, "center", { on: "window", container: { tag: "FrameLayout" } })] : [];
    return { gives: [like(rule.gives.width, size, { on: "window" }), like(rule.gives.height, size, { on: "window" }), ...middle] };
  },

  /** What lies behind a window: nothing but black, unless the window lets it through. */
  behindWindow({ rule, given, around, like }) {
    const on = "behindWindow";
    if (given("windowShowWallpaper") === true) return { gives: [like(rule.gives, around(rule.wallpaper, "the picture of the wallpaper"), { on })] };
    if (given("windowIsTranslucent") === false) return { gives: [like(rule.gives, BLACK, { on })] };
    return {};
  },

  /** A window whose ratio, or direction, does not fit the display leaves a part of it empty. */
  windowInDisplay({ rule, read, around, like, given }) {
    const { width, height } = screenOf({ rule, around });
    const [long, short] = [Math.max(width, height), Math.min(width, height)];
    const [least, most] = [given("minAspectRatio"), given("maxAspectRatio")];
    if (read.some(({ path }) => path.endsWith("screenOrientation"))) {
      const wanted = String(given("screenOrientation"));
      const isUpright = /portrait/i.test(wanted) ? true : /landscape/i.test(wanted) ? false : undefined;
      if (isUpright === undefined || isUpright === height >= width) return {};
      // The display keeps its direction on large screens, and the window lies in it as a strip.
      const strip = (short * short) / long;
      return windowOf({ rule, like }, isUpright ? { width: strip, height: short } : { width: short, height: strip });
    }
    let sides = [long, short];
    if (most !== undefined && long / short > most) sides = [short * most, short];
    if (least !== undefined && sides[0] / sides[1] < least) sides = [sides[0], sides[0] / least];
    return windowOf({ rule, like }, width < height ? { width: sides[1], height: sides[0] } : { width: sides[0], height: sides[1] });
  },

  /** The first size of a window that the user may move. */
  freeWindow({ rule, read, around, like }) {
    if (around(rule.mode, "whether the app runs in a window that the user may move") !== true) return {};
    const display = screenOf({ rule, around });
    const side = ({ path }) => (path.endsWith("Width") ? "width" : "height");
    return { gives: read.map((fact) => like(rule.gives[side(fact)], lengthOn(fact, display[side(fact)]), { ...dp, on: "window" })) };
  },

  /** An app widget as large as the cells of the launcher that it asks for. */
  launcherCells({ rule, given, around, like }) {
    const cell = around(rule.cell, "the size of one cell of the launcher");
    const size = (name, side) => (given(name) === undefined ? [] : [like(rule.gives[side], numberOf(given(name), name) * numberOf(cell?.[side], side), dp)]);
    return { gives: [...size("targetCellWidth", "width"), ...size("targetCellHeight", "height")] };
  },

  /** How far a window keeps clear of a cutout of the display. */
  cutout({ rule, given, around, like }) {
    const mode = given("windowLayoutInDisplayCutoutMode");
    if (mode === "always") return {};
    const cut = around(rule.cutout, "the cutout of the display");
    const { width, height } = screenOf({ rule, around });
    const isShort = (edge) => (height >= width ? ["top", "bottom"] : ["left", "right"]).includes(edge);
    const bars = mode === "default" ? around(rule.bars, "the system bars") : {};
    // By default the window goes under a cutout only where a system bar covers it whole.
    const keeps = (edge) => (mode === "shortEdges" ? !isShort(edge) : mode === "never" || inset(cut, edge) > inset(bars, edge));
    const edges = Object.fromEntries(EDGES.filter((edge) => inset(cut, edge) > 0 && keeps(edge)).map((edge) => [edge, { value: inset(cut, edge), ...dp }]));
    return { gives: Object.entries(edges).map(([edge, value]) => like(`${rule.gives}${edge[0].toUpperCase()}${edge.slice(1)}`, value.value, { ...dp, on: "behindWindow" })) };
  },

  /** A window that does not go from edge to edge keeps its content between the system bars. */
  betweenBars({ rule, given, around, like }) {
    if (given("windowOptOutEdgeToEdgeEnforcement") !== true) return {};
    const bars = around(rule.bars, "the system bars");
    return { gives: ["top", "bottom"].map((edge) => like(`${rule.gives}${edge === "top" ? "Top" : "Bottom"}`, inset(bars, edge), { ...dp, on: "window" })) };
  },

  /** An action bar on a narrow screen moves its actions into a bar at the bottom. */
  splitBar({ rule, given, around, like }) {
    if (given("uiOptions") !== "splitActionBarWhenNarrow") return {};
    const isNarrow = around(rule.isNarrow, "whether the screen is narrow") === true;
    return { gives: [like(rule.gives, isNarrow ? "visible" : "gone", { on: "splitBar" })] };
  },

  /** An app that says nothing about right to left is always laid out from the left. */
  rightToLeft({ rule, given, around, like }) {
    const direction = given("supportsRtl") === true ? around(rule.direction, "the direction of the user's language") : "ltr";
    return { gives: [like(rule.gives, direction, { on: "window" })] };
  },
};
