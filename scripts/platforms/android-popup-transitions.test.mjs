// A popup window that comes or goes by the transitions of its style, against what the framework
// did on the Android host (`popup-*` in fixtures/native-motion/android.json): the platform's popup
// reveals itself from its anchor while it fades in, and fades out as it goes.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertMotion } from "./convert-motion.mjs";
import { windowAt } from "./window-values.mjs";

const { takes } = JSON.parse(readFileSync(new URL("../../fixtures/native-motion/android.json", import.meta.url), "utf8"));
const from = { syntax: "attribute", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
/** The host writes its values to three places. */
const NEAR = 0.001;
/** The transition starts on the frame after the change, which the host draws every 20 ms. */
const LATE = 40;
/** The popup of PopupTakes: its background, and the anchor above it relative to the popup. */
const POPUP = { size: [200, 300], epicenter: [20, -40, 100, 40], density: 2, refreshRate: 50 };
const ENTER_ONLY = { popupEnterTransition: "@android:transition/popup_window_enter", popupElevation: 16 };
const TAKES = { "popup-enter": ["popupEnterTransition"], "popup-exit": ["popupExitTransition"], "popup-exit-of-enter": ["popupExitTransition", ENTER_ONLY] };

const popup = (attribute, more = {}) => convertMotion([{ from, platform: "Android", motion: "popupTransition", attribute, theme: "Theme.Material", popupStyle: "listPopupWindowStyle", ...POPUP, ...more }], { target: "view" });

/** The keyframe of a track that is shown at a time: the reveal has one for each frame. */
function frameAt(track, timing, time) {
  const share = Math.min(Math.max((time - (timing.delayMs ?? 0)) / timing.durationMs, 0), 1);
  return track.keyframes.find(({ offset }) => offset >= share - 1e-9).value;
}

/** x, y, the height that the reveal adds, the clip's edges and alpha of the popup at a time. */
function shownAt(animations, time) {
  const reveal = animations.find(({ tracks }) => tracks.some(({ property }) => property === "clipShape"));
  const { alpha } = windowAt(animations.filter((animation) => animation !== reveal), time, { width: 200, height: 300 });
  if (!reveal) return [0, 0, 0, 0, 0, 200, 300, alpha];
  const [moved, clip, raised] = reveal.tracks.map((track) => frameAt(track, reveal.timing, time));
  const { x, y, width, height } = clip.clips[0].shape.xywh;
  const { translate } = moved.operations[0];
  return [translate.x.value, translate.y.value, raised.value - 16, x.value, y.value, x.value + width.value, y.value + height.value, alpha];
}

test("a popup comes and goes as the framework shows it for the transitions of its style", () => {
  for (const [name, [attribute, items]] of Object.entries(TAKES)) {
    const { animations, unresolved } = popup(attribute, items ? { items, theme: undefined } : {});
    assert.deepEqual(unresolved, [], name);
    // The first frame is read once the change is made.
    for (const [time, ...row] of takes[name].frames.slice(1)) {
      const shown = shownAt(animations, time - LATE);
      // A popup that is not shown is drawn no more: the framework puts its alpha back then.
      if (!row[8]) {
        assert.ok(shown[7] <= NEAR, `${name} at ${time} ms is still shown`);
        continue;
      }
      // The framework drops the clip when the reveal ends; the whole background is shown.
      const expected = row[3] === -1 ? [...row.slice(0, 3), 0, 0, 200, 300, row[7]] : row.slice(0, 8);
      shown.forEach((value, at) => assert.ok(Math.abs(value - expected[at]) <= NEAR, `${name} column ${at} at ${time} ms: ${value}, not ${expected[at]}`));
    }
  }
});

test("the style that the theme names for a kind of popup gives its transitions", () => {
  const types = ({ animations }) => animations.map(({ tracks }) => tracks.map(({ property }) => property).join(" "));
  assert.deepEqual(types(popup("popupEnterTransition")), ["transform clipShape elevation", "opacity"]);
  // The plain theme's popups have a window animation style and no transition.
  assert.deepEqual(popup("popupEnterTransition", { theme: "Theme" }).animations, []);
  assert.deepEqual(popup("popupExitTransition", { items: { popupEnterTransition: "@android:transition/popup_window_enter", popupExitTransition: "@null" }, theme: undefined }).animations, []);
  assert.match(popup("popupEnterTransition", { popupStyle: undefined }).unresolved[0].reason, /style attribute of the theme/);
});

test("a popup without an anchor reveals itself from its middle, and one whose anchor is not known says so", () => {
  const { animations } = popup("popupEnterTransition", { epicenter: null });
  const [moved, clip] = animations[0].tracks.map(({ keyframes }) => keyframes[0].value);
  assert.deepEqual([moved.operations[0].translate.x.value, moved.operations[0].translate.y.value], [0, 0]);
  assert.deepEqual(clip.clips[0].shape.xywh, { x: { value: 100, unit: "dp" }, y: { value: 150, unit: "dp" }, width: { value: 0, unit: "dp" }, height: { value: 0, unit: "dp" } });
  const { epicenter, ...unknown } = POPUP;
  assert.equal(epicenter.length, 4);
  const given = convertMotion([{ from, platform: "Android", motion: "popupTransition", attribute: "popupEnterTransition", theme: "Theme.Material", popupStyle: "listPopupWindowStyle", ...unknown }], { target: "view" });
  assert.match(given.unresolved[0].reason, /anchor/);
});
