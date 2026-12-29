// Attributes of Android windows. The window draws the background of the status and the
// navigation bar itself, takes its size from the display, and keeps clear of a cutout; the
// system only draws the icons in the bars. The caller gives the facts of the display.
//
// Facts: https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/core/java/com/android/internal/policy/DecorView.java
// (Apache-2.0), and https://developer.android.com/reference/android/R.attr.
import { partFacts } from "./android-parts.mjs";
import { display, measurement, placed } from "./observations.mts";
import { numberOf } from "./scroll-facts.mts";

function screenOf(rule, around) {
  const size = around(rule.display, "the size of the display");
  return { width: numberOf(size?.width, "width"), height: numberOf(size?.height, "height") };
}

const dimension = ({ path, unit, value }) => ({ path, unit, value: unit === "percent" ? measurement(value) : value });
const ratio = (value) => value === undefined ? undefined : measurement(value);
const windowFacts = (name, { gives }, input, like) => placed(display(name, { gives, ...input }), like);

export const androidWindowRules = {
  /** The background that a window draws behind one of the system bars. */
  barBackground({ rule, given, near, facts, around, like }) {
    const color = facts.findLast(({ path }) => path === rule.color)?.value;
    const translucent = given(rule.translucent);
    const draws = translucent === true ? undefined : given("windowDrawsSystemBarBackgrounds") ?? near("windowDrawsSystemBarBackgrounds");
    const contrast = translucent !== true && draws !== false && given(rule.contrast) === true;
    const alpha = color == null ? 0 : color[3];
    const light = contrast && alpha === 0 ? given(rule.light) : undefined;
    return partFacts("barBackground", { rule, translucent, draws, contrast, alpha, light }, like,
      () => ({ value: around(rule.dark, "the dark neutral color of the system") }));
  },

  barDivider: ({ rule, read, like }) => partFacts("barDivider", rule.gives, like, () => read.at(-1)),

  leastWidth({ rule, read, around, like }) {
    return windowFacts("leastWidth", rule, { display: screenOf(rule, around), read: read.map(dimension) }, like);
  },

  floating({ rule, given, like }) {
    return windowFacts("floating", rule, { floating: given("windowIsFloating") }, like);
  },

  /** What lies behind a window: nothing but black, unless the window lets it through. */
  behindWindow({ rule, given, around, like }) {
    const wallpaper = given("windowShowWallpaper") === true;
    const translucent = wallpaper ? undefined : given("windowIsTranslucent");
    return partFacts("behindWindow", { gives: rule.gives, wallpaper, translucent }, like,
      () => ({ value: around(rule.wallpaper, "the picture of the wallpaper") }));
  },

  windowInDisplay({ rule, read, around, like, given }) {
    const size = screenOf(rule, around);
    // A declared orientation with no value is different from no declaration.
    const orientation = read.some(({ path }) => path.endsWith("screenOrientation")) ? String(given("screenOrientation")) : undefined;
    if (orientation !== undefined) return windowFacts("windowInDisplay", rule, { display: size, orientation }, like);
    const least = given("minAspectRatio");
    const most = given("maxAspectRatio");
    return windowFacts("windowInDisplay", rule, { display: size, least: ratio(least), most: ratio(most) }, like);
  },

  freeWindow({ rule, read, around, like }) {
    const enabled = around(rule.mode, "whether the app runs in a window that the user may move") === true;
    const input = enabled ? { display: screenOf(rule, around), read: read.map(dimension) } : {};
    return windowFacts("freeWindow", rule, { enabled, ...input }, like);
  },

  launcherCells({ rule, given, around, like }) {
    const cell = around(rule.cell, "the size of one cell of the launcher");
    return windowFacts("launcherCells", rule, { cell, targetCellWidth: given("targetCellWidth"), targetCellHeight: given("targetCellHeight") }, like);
  },

  cutout({ rule, given, around, like }) {
    const mode = given("windowLayoutInDisplayCutoutMode");
    if (mode === "always") return windowFacts("cutout", rule, { mode }, like);
    const cut = around(rule.cutout, "the cutout of the display");
    const size = screenOf(rule, around);
    const bars = mode === "default" ? around(rule.bars, "the system bars") : undefined;
    return windowFacts("cutout", rule, { mode, cut, display: size, bars }, like);
  },

  betweenBars({ rule, given, around, like }) {
    const enabled = given("windowOptOutEdgeToEdgeEnforcement") === true;
    const bars = enabled ? around(rule.bars, "the system bars") : undefined;
    return windowFacts("betweenBars", rule, { enabled, bars }, like);
  },

  /** An action bar on a narrow screen moves its actions into a bar at the bottom. */
  splitBar({ rule, given, around, like }) {
    if (given("uiOptions") !== "splitActionBarWhenNarrow") return {};
    const narrow = around(rule.isNarrow, "whether the screen is narrow");
    return partFacts("splitBar", { gives: rule.gives, narrow }, like);
  },

  rightToLeft({ rule, given, around, like }) {
    const supported = given("supportsRtl") === true;
    return partFacts("rightToLeft", { gives: rule.gives, supported }, like,
      () => ({ value: around(rule.direction, "the direction of the user's language") }));
  },
};
