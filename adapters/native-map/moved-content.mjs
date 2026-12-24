// Content that a state of its container has moved: a row that is swiped aside, and the disc
// that a pull brings down. Where it stands follows from the state the application gives.
//
// Facts: https://developer.android.com/reference/kotlin/androidx/compose/material3/SwipeToDismissBoxState,
// https://developer.android.com/reference/kotlin/androidx/compose/material3/pulltorefresh/PullToRefreshDefaults
import { overlay } from "./overlays.mjs";

const isText = (value) => typeof value === "string";
const isNode = (value) => !!value && typeof value === "object" && isText(value.type);
const isContent = (value) => [value].flat().every((item) => isText(item) || isNode(item));
const lastName = (value) => (isText(value) ? value.split(".").at(-1) : value);
const dp = (value) => ({ value: value + 0, unit: "dp" });
const length = (value) => ({ kind: "length", ...dp(value) });

// How far the row stands from its place at rest, as a part of its width, in the reading direction.
const RESTS = { Settled: 0, StartToEnd: 1, EndToStart: -1 };

/** Where a swiped row stands. `undefined` when the state does not say it. */
function shareOf({ currentValue = "Settled", targetValue = currentValue, progress, enableDismissFromStartToEnd = true, enableDismissFromEndToStart = true }) {
  const reaches = { Settled: true, StartToEnd: enableDismissFromStartToEnd, EndToStart: enableDismissFromEndToStart };
  const [from, to] = [currentValue, targetValue].map((value) => (reaches[lastName(value)] ? RESTS[lastName(value)] : undefined));
  if (from === undefined || to === undefined) return;
  // `progress` is 1 while nothing moves, so it says something only between two places.
  if (from === to) return from;
  return Number.isFinite(progress) && progress >= 0 && progress <= 1 ? from + (to - from) * progress : undefined;
}

export const movedContentActions = {
  /** What stands behind a row, and the row itself, moved as far as the swipe has gone. */
  swipedAside(found, value, { given }) {
    const share = shareOf(given);
    if (share === undefined || !isContent(value)) return false;
    const row = { type: "content", declares: [["position", "relative"]], children: found.children };
    if (share) row.declares.push([lastName(given.layoutDirection) === "Rtl" ? "right" : "left", `${share * 100}%`]);
    found.children = [...(value === null ? [] : [overlay("behind", [value].flat())]), row];
    found.style.push(["position", "relative"]);
  },
};
