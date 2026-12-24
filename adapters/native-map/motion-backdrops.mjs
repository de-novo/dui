// The backdrop that the system lays on the screen, under every window, while the windows of an
// Android navigation move (source model §9). A window animation that shows one (`showBackdrop`)
// gives it the color of the navigation's options, else its own `backdropColor`, else the opaque
// `colorBackground` of the task's theme, always opaque. A task that opens or closes lays the
// system's overview background there. The backdrop stays until every window has finished. The
// facts are those of the framework's public source: TransitionAnimationHelper
// .getTransitionBackgroundColorIfSet and DefaultTransitionHandler.startAnimation in the window
// manager's shell, the window manager's Transition (the change's background color) and
// Activity.setTaskDescription, https://android.googlesource.com/platform/frameworks/base/+/main/
import { isAnimator, lengthOf, navigationResource } from "./motion-navigation.mjs";
import { gap } from "./motion-table.mjs";

/** An Android color as `#rrggbb`, without its alpha, which the backdrop does not have. */
function opaque(value, what) {
  const hex = typeof value === "string" && value.match(/^#([0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8})$/i);
  if (!hex) return gap("The color is a resource of the application", what);
  const digits = hex[1].length <= 4 ? [...hex[1]].map((digit) => digit + digit).join("") : hex[1];
  return "#" + digits.slice(-6).toLowerCase();
}

/** Whether a color has no alpha at all, which is no color for the backdrop. */
const isClear = (value) => typeof value === "string" && /^#(0{3,4}|0{6}|00[0-9a-f]{6})$/i.test(value);

/** The color a window gives the backdrop, or none (getTransitionBackgroundColorIfSet). */
function colorOf(fact, given) {
  if (!given.showBackdrop) return undefined;
  if (fact.optionsColor !== undefined && !isClear(fact.optionsColor)) return opaque(fact.optionsColor, "optionsColor");
  if (given.backdropColor !== undefined && !isClear(given.backdropColor)) return opaque(given.backdropColor, "backdropColor");
  const background = fact.colorBackground ?? gap("The backdrop takes the colorBackground of the task's theme, which is a fact of the application");
  // The task takes the theme's color only where it is opaque (Activity.setTaskDescription).
  return /^#([0-9a-f]{6}|ff[0-9a-f]{6}|f[0-9a-f]{3})$/i.test(background) ? opaque(background, "colorBackground") : undefined;
}

/** The backdrop of the screen for the windows of a navigation, each a `navigation` fact without
 * its own source, and how long the transition runs. */
export function backdropMotion(fact) {
  const windows = (fact.windows ?? gap("The backdrop reads the windows of the navigation")).map((window) => ({ window, ...navigationResource({ ...fact, ...window }) }));
  // Only the window animations of the system lay a backdrop; a fragment's animators do not.
  const shown = windows.filter(({ resource }) => resource && !isAnimator(resource));
  const isTask = windows.some(({ window }) => /^task(Open|Close)/.test(window.attribute));
  if (isTask && fact.translucent !== true && fact.wallpaper !== true) gap("A task that opens or closes lays the overview background of the system's palette under its windows, unless one is translucent or the wallpaper shows");
  const colors = [...new Set(shown.map(({ resource }) => colorOf(fact, resource.arguments ?? {})).filter(Boolean))];
  if (!colors.length) return [];
  if (colors.length > 1) gap("Windows that show backdrops of different colors give the one of the last change of the transition", colors.join(" "));
  const durationMs = Math.max(...shown.map(({ resource }) => lengthOf(resource)));
  const color = { kind: "color", value: colors[0] };
  return [{ trigger: { kind: "change" }, timing: { durationMs }, tracks: [{ property: "background", keyframes: [0, 1].map((offset) => ({ offset, value: color })) }] }];
}
