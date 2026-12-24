// Windows that a navigation brings or takes away on Android, against what the framework did on
// the Android host (`window-*` and `curve-*` in fixtures/native-motion/android.json): the theme's
// window animation style names a resource for the attribute, and the resource runs on the window,
// or, for a fragment, its animators run on the fragment's view.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { approximated } from "../../adapters/native-map/motion-approximated.mjs";
import { convertMotion } from "./convert-motion.mjs";
import { windowAt } from "./window-values.mjs";

const { takes } = JSON.parse(readFileSync(new URL("../../fixtures/native-motion/android.json", import.meta.url), "utf8"));
const from = { syntax: "attribute", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
const convert = (fact) => convertMotion([{ from, platform: "Android", motion: "navigation", ...fact }], { target: "card" });
/** The host writes its values to three places. */
const NEAR = 0.001;
const windows = Object.entries(takes).filter(([name]) => name.startsWith("window-"));
const screen = (take) => ({ window: take.given.window, screen: take.given.window, screenCornerRadius: 28 });
const named = (style, attribute) => takes[`window-${style}-${attribute}`];

test("a window moves as the framework moves it for each attribute of the platform's styles", () => {
  assert.equal(windows.length, 40);
  for (const [name, take] of windows) {
    const { windowAnimationStyle, attribute, window, resource } = take.given;
    // An animator starts with the frame after the one it is started in, as on a device.
    const late = resource.startsWith("@android:animator/") ? 20 : 0;
    const { animations, unresolved } = convert({ windowAnimationStyle, attribute, ...screen(take) });
    assert.deepEqual(unresolved, [], name);
    const box = { width: window[0], height: window[1] };
    // The first frame is read before the window has drawn with the animation.
    for (const [time, scaleX, scaleY, x, y, alpha, ...rest] of take.frames.slice(1)) {
      if (!rest.at(-1)) continue;
      const shown = windowAt(animations, time - late, box);
      const pairs = [[shown.scaleX, scaleX], [shown.scaleY, scaleY], [shown.x, x], [shown.y, y], [shown.alpha, alpha], ...shown.extension.map((side, index) => [side, -rest[index]])];
      for (const [actual, expected] of pairs) assert.ok(Math.abs(actual - expected) <= NEAR, `${name} at ${time} ms: ${actual}, not ${expected}`);
    }
  }
});

test("a path interpolator reads the table that the platform makes of its curve", () => {
  const { frames } = takes["curve-pathInterpolator-0.5-1.0"];
  const { points } = approximated([[0.5, 1, 1, 1]], 0.002);
  const at = (share) => {
    const next = points.findIndex(({ input }) => input > share);
    if (next < 1) return points.at(next === 0 ? 0 : -1).output;
    const [one, other] = [points[next - 1], points[next]];
    return one.output + ((share - one.input) / (other.input - one.input)) * (other.output - one.output);
  };
  for (const [share, thousandths] of frames) assert.ok(Math.abs(at(share) * 1000 - thousandths) <= NEAR, `${share}: ${at(share) * 1000}, not ${thousandths}`);
  // The curve itself is more than a thousandth away from the table at a tenth of the time.
  const exact = 0.19;
  assert.ok(Math.abs(exact * 1000 - frames.find(([share]) => share === 0.1)[1]) > 0.5);
});

test("the stacking and the corners of a moving window are those of its set", () => {
  const take = named("Animation.Activity", "taskOpenEnterAnimation");
  const { animations } = convert({ windowAnimationStyle: "Animation.Activity", attribute: "taskOpenEnterAnimation", ...screen(take) });
  const around = animations.find(({ tracks }) => tracks.some(({ property }) => property === "zIndex"));
  assert.deepEqual([around.trigger, around.timing.durationMs], [{ kind: "presence", phase: "enter" }, 500]);
  const clip = around.tracks.find(({ property }) => property === "clipShape").keyframes[0].value.clips[0].shape.inset.round.topLeft;
  assert.deepEqual(clip, { x: { value: 28, unit: "dp" }, y: { value: 28, unit: "dp" } });
  // The window that leaves stays under the one that comes.
  const exit = convert({ windowAnimationStyle: "Animation.Activity", attribute: "taskOpenExitAnimation", ...screen(take) }).animations;
  assert.ok(!exit.some(({ tracks }) => tracks.some(({ property }) => property === "zIndex")));
});

test("the style and the resources of the application take the place of the platform's", () => {
  const take = named("Animation.Activity", "activityOpenEnterAnimation");
  const fade = { type: "alpha", arguments: { fromAlpha: 0, toAlpha: 1, duration: 120 } };
  const styles = { "AppTheme.Windows": { activityOpenEnterAnimation: "@anim/fade", activityOpenExitAnimation: "@null" } };
  const own = (attribute) => convert({ windowAnimationStyle: "AppTheme.Windows", attribute, styles, resources: { "@anim/fade": fade }, ...screen(take) });
  const [shown] = own("activityOpenEnterAnimation").animations;
  assert.deepEqual([shown.trigger.phase, shown.timing.durationMs, shown.tracks[0].property], ["enter", 120, "opacity"]);
  // @null, and an attribute the style does not name, show the window at once.
  assert.deepEqual(own("activityOpenExitAnimation"), { ...own("activityOpenExitAnimation"), animations: [], unresolved: [] });
  assert.deepEqual(own("taskOpenEnterAnimation").animations, []);
});

test("a navigation without the facts around it stays unresolved", () => {
  const take = named("Animation.Activity", "taskOpenEnterAnimation");
  const reason = (fact) => convert(fact).unresolved[0]?.reason ?? "";
  const full = { windowAnimationStyle: "Animation.Activity", attribute: "taskOpenEnterAnimation", ...screen(take) };
  assert.match(reason({ ...full, attribute: undefined }), /names the attribute/);
  assert.match(reason({ ...full, windowAnimationStyle: undefined }), /names its window animation style/);
  assert.match(reason({ ...full, windowAnimationStyle: "AppTheme.Windows" }), /fact of the application/);
  assert.match(reason({ ...full, screenCornerRadius: undefined }), /corners of the screen/);
  const dialog = { ...full, windowAnimationStyle: "Animation.Activity", attribute: "launchTaskBehindSourceAnimation", window: [200, 300] };
  assert.match(reason(dialog), /share of the screen/);
});

test("the animators of a fragment's set run together or one after the other", () => {
  const take = named("Animation.Activity", "fragmentOpenEnterAnimation");
  const animator = (propertyName, valueFrom, valueTo, more = {}) => ({ type: "objectAnimator", arguments: { propertyName, valueFrom, valueTo, duration: 100, ...more } });
  const set = (ordering, children) => ({ type: "set", arguments: ordering ? { ordering } : {}, children });
  const run = (resource) => convert({ windowAnimationStyle: "App.Fragments", attribute: "fragmentOpenEnterAnimation", styles: { "App.Fragments": { fragmentOpenEnterAnimation: "@animator/in" } }, resources: { "@animator/in": resource }, ...screen(take) });
  const starts = (resource) => run(resource).animations.map(({ timing }) => [timing.delayMs ?? 0, timing.durationMs]);
  const parts = [animator("alpha", 0, 1), animator("translationX", "48dp", 0, { startOffset: 20 })];
  assert.deepEqual(starts(set(undefined, parts)), [[0, 100], [20, 100]]);
  assert.deepEqual(starts(set("sequentially", parts)), [[0, 100], [120, 100]]);
  assert.deepEqual(starts(set("sequentially", [set(undefined, parts), animator("scaleX", 1, 2)])), [[0, 100], [20, 100], [120, 100]]);
  const [, moved] = run(set(undefined, parts)).animations;
  assert.deepEqual(moved.tracks[0].keyframes[0].value.operations[0].translate.x, { value: 48, unit: "dp" });
  assert.equal(moved.trigger.phase, "enter");
  assert.match(run(set(undefined, [animator("alpha", undefined, 1)])).unresolved[0].reason, /starts from the view's own/);
});

test("a popup window moves by its own animation style, or drops down by the platform's", () => {
  const popup = (more) => convert({ popup: true, attribute: "windowEnterAnimation", window: [200, 300], screen: [360, 640], ...more });
  const down = convert({ windowAnimationStyle: "Animation.DropDownDown", attribute: "windowEnterAnimation", window: [200, 300], screen: [360, 640] });
  assert.deepEqual(popup({ isDropDown: true }).animations, down.animations);
  assert.deepEqual(popup({ isDropDown: true, popupAnimationStyle: "@android:style/Animation.PopupWindow" }).animations, down.animations);
  assert.notDeepEqual(popup({ isDropDown: true, aboveAnchor: true }).animations, down.animations);
  // A popup that does not drop down, or one whose style is @empty (the Material list popups, which run transitions), has no window animation.
  assert.deepEqual([popup({ isDropDown: false }), popup({ isDropDown: true, popupAnimationStyle: "@empty" })].map(({ animations }) => animations), [[], []]);
  assert.equal(popup({ popupAnimationStyle: "@android:style/Animation.Dialog" }).animations.length > 0, true);
  assert.match(popup({}).unresolved[0].reason, /drops down/);
});

test("an input method's theme names the fades of its fullscreen area as the extract view comes and goes", () => {
  const { themes, resources } = JSON.parse(readFileSync(new URL("../../rules/input/android-windows.v1.json", import.meta.url), "utf8"));
  const shown = (item, phase) => {
    const { animations, unresolved } = convertMotion([{ from, platform: "Android", motion: "effect", ...resources[themes["Theme.Material.InputMethod"][item]], trigger: { kind: "presence", phase } }], { target: "area" });
    assert.deepEqual(unresolved, []);
    return animations.map(({ trigger, timing, tracks }) => [trigger.phase, timing.durationMs, timing.easing.kind, tracks[0].property, ...tracks[0].keyframes.map(({ value }) => value.value)]);
  };
  // config_shortAnimTime, decelerating in and accelerating out.
  assert.deepEqual(shown("imeExtractEnterAnimation", "enter"), [["enter", 200, "flipped", "opacity", 0, 1]]);
  assert.deepEqual(shown("imeExtractExitAnimation", "exit"), [["exit", 200, "power", "opacity", 1, 0]]);
  assert.equal(themes["Theme.DeviceDefault.InputMethod"].imeExtractEnterAnimation, "@android:anim/input_method_extract_enter");
});

test("the screen has the backdrop that a window animation shows, of the first color that the navigation gives", () => {
  const resources = {
    "@anim/open": { type: "set", arguments: { showBackdrop: true, backdropColor: "#ff102030" }, children: [{ type: "alpha", arguments: { fromAlpha: 0, toAlpha: 1, duration: 200 } }] },
    "@anim/plain": { type: "set", arguments: { showBackdrop: true }, children: [{ type: "alpha", arguments: { fromAlpha: 0, toAlpha: 1, duration: 200 } }] },
    "@anim/close": { type: "alpha", arguments: { fromAlpha: 1, toAlpha: 0, duration: 450 } },
  };
  const styles = { "Animation.Mine": { activityOpenEnterAnimation: "@anim/open", activityOpenExitAnimation: "@anim/close", taskOpenEnterAnimation: "@anim/open" }, "Animation.Plain": { activityOpenEnterAnimation: "@anim/plain", activityOpenExitAnimation: "@anim/close" } };
  const windows = [{ attribute: "activityOpenEnterAnimation" }, { attribute: "activityOpenExitAnimation" }];
  const backdrop = (more) => convertMotion([{ from, platform: "Android", motion: "navigationBackdrop", windowAnimationStyle: "Animation.Mine", styles, resources, windows, ...more }], { target: "screen" });
  const shown = (more) => {
    const { animations, unresolved } = backdrop(more);
    assert.deepEqual(unresolved, []);
    return animations.map(({ timing, tracks }) => [timing.durationMs, tracks[0].property, tracks[0].keyframes[0].value.value]);
  };
  // The backdrop stays until the window that goes has finished too.
  assert.deepEqual(shown({}), [[450, "background", "#102030"]]);
  assert.deepEqual(shown({ optionsColor: "#80aabbcc" }), [[450, "background", "#aabbcc"]]);
  // Without its own color the backdrop takes the theme's, where it is opaque.
  assert.deepEqual(shown({ windowAnimationStyle: "Animation.Plain", colorBackground: "#fffafafa" }), [[450, "background", "#fafafa"]]);
  assert.deepEqual(shown({ windowAnimationStyle: "Animation.Plain", colorBackground: "#80fafafa" }), []);
  assert.deepEqual(shown({ windowAnimationStyle: "Animation.Activity" }), []);
  assert.match(backdrop({ windowAnimationStyle: "Animation.Plain" }).unresolved[0].reason, /colorBackground/);
  assert.match(backdrop({ windows: [{ attribute: "taskOpenEnterAnimation" }] }).unresolved[0].reason, /overview background/);
  assert.deepEqual(shown({ windows: [{ attribute: "taskOpenEnterAnimation" }], translucent: true }), [[200, "background", "#102030"]]);
});

test("a shown window whose frame moves slides from its old place, unless its theme or a pinned window says not", () => {
  const moved = (more) => convertMotion([{ from, platform: "Android", motion: "windowMove", theme: "Theme.Material", before: [20, 300], after: [20, 120], ...more }], { target: "dialog" });
  const { animations, unresolved } = moved({});
  assert.deepEqual(unresolved, []);
  const [{ timing, tracks }] = animations;
  // window_move_from_decor: config_mediumAnimTime, decelerate_quint.
  assert.deepEqual([timing.durationMs, timing.easing], [400, { kind: "flipped", easing: { kind: "power", exponent: 5 } }]);
  assert.deepEqual(tracks[0].keyframes.map(({ value }) => value.operations[0].translate.y.value), [180, 0]);
  assert.deepEqual([moved({ windowNoMoveAnimation: true }).animations, moved({ pinned: true }).animations, moved({ after: [20, 300] }).animations], [[], [], []]);
  assert.match(moved({ theme: undefined }).unresolved[0].reason, /windowNoMoveAnimation/);
});
