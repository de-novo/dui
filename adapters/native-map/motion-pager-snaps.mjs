// Where the fling of a Compose pager goes and where it snaps (PagerDefaults.flingBehavior and its
// SnapLayoutInfoProvider, source model §9). The decay says how many pages the fling would pass,
// `pagerSnapDistance` holds that within its pages of the page it starts from, and the decay goes
// to one page short of there. A fast fling then snaps to the next page bound the way it goes. A
// slow one goes by the drag that ended in it: past `snapPositionalThreshold` of a page to the
// next bound, past the smaller of 56 dp and half a page back to the bound it left, otherwise to
// the nearest one.
// https://android.googlesource.com/platform/frameworks/support/+/androidx-main/compose/foundation/foundation/src/commonMain/kotlin/androidx/compose/foundation/gestures/snapping/PagerSnapLayoutInfoProvider.kt
//
// The pages snap at their start, or at the `snapPositions` of a carousel. The fact has the
// `pageSize` and `pageSpacing`, the `pageCount`,
// the `bounds` of the scroll position, and `dragDelta`: how far the finger went from where it went down to where it went up,
// along the pager, which is 0 for a fling the application starts.
import { gap, numberOf } from "./motion-table.mjs";

/** The smallest drag, in dp, that leaves a page for the one before (DefaultPositionThreshold). */
const POSITION_DP = 56;

/** The facts of the pager. */
export function pagerOf(fact) {
  if (fact.pageSize === undefined || fact.pageCount === undefined || !Array.isArray(fact.bounds)) gap("pagerFling");
  if (fact.dragDelta === undefined) gap("pagerDrag");
  const number = (value, name) => numberOf(fact.platform, value, name);
  return {
    pageSize: number(fact.pageSize, "pageSize"),
    spacing: number(fact.pageSpacing ?? 0, "pageSpacing"),
    count: number(fact.pageCount, "pageCount"),
    bounds: fact.bounds.map((bound) => number(bound, "bounds")),
    drag: number(fact.dragDelta, "dragDelta"),
    rtl: fact.rtl === true,
    positions: snapPositionsOf(fact, number),
  };
}

/** Where each page snaps in the viewport: at its start, or where the layout puts it, as a carousel
 * does by its keylines (KeylineSnapPosition); the adapter gives those as `snapPositions`. */
function snapPositionsOf(fact, number) {
  if (fact.snapPositions === undefined) return undefined;
  if (!Array.isArray(fact.snapPositions) || fact.snapPositions.length !== Number(fact.pageCount)) gap("The snap positions are not one for each page");
  return fact.snapPositions.map((position) => number(position, "snapPositions"));
}

/** The scroll places at which a page stands at its snap position, where it snaps
 * (calculateDistanceToDesiredSnapPosition). */
export const pagePoints = ({ pageSize, spacing, count, positions }) =>
  Array.from({ length: count }, (_, page) => page * (pageSize + spacing) - (positions?.[page] ?? 0));

/** How many pages the fling may pass from the page it starts from. */
function pagesLimit(fact, rule) {
  // A snap distance that keeps the page the decay suggests limits nothing.
  if (rule.pages === "suggested") return Infinity;
  const given = fact.arguments?.[rule.snapDistance];
  if (given === undefined) return rule.pages;
  if (given?.type !== rule.atMost) gap("A snap distance of the application decides how far the fling goes", given?.type ?? given);
  return numberOf(fact.platform, given.arguments?.pages ?? gap("The snap distance names no number of pages"), "pages");
}

const clamp = (value, low, high) => Math.min(Math.max(value, low), high);

/** How far the decay goes: one page short of the page the fling goes to. */
export function pagerShort(fact, rule, layout, decayDistance) {
  const { pageSize, spacing, count } = layout.pager;
  const page = pageSize + spacing;
  if (page === 0) return 0;
  const first = Math.floor((layout.shownFrom - pageSize) / page) + 1;
  const start = layout.velocity < 0 ? first + 1 : first;
  const limit = pagesLimit(fact, rule);
  const target = clamp(start + Math.trunc(decayDistance / page), 0, count);
  const corrected = clamp(clamp(target, Math.max(start - limit, 0), start + limit), 0, count);
  const short = Math.max(Math.abs((corrected - start) * page) - page, 0);
  return short === 0 ? 0 : short * Math.sign(layout.velocity);
}

/** Whether the content scrolls forward: by the speed for a fling the application starts, by the
 * drag otherwise (a finger that goes back moves the content forward). */
const isForward = (pager, speed) => (Math.trunc(pager.drag) === 0 ? speed >= 0 : pager.drag <= 0);

/** The page bounds before and after `place`, held at the ends of the scroll position. */
function boundsAround(pager, points, place, speed) {
  const offsets = points.map((point) => point - place);
  let lower = Math.max(-Infinity, ...offsets.filter((offset) => offset <= 0));
  let upper = Math.min(Infinity, ...offsets.filter((offset) => offset >= 0));
  if (lower === -Infinity) lower = upper;
  if (upper === Infinity) upper = lower;
  const forward = isForward(pager, speed);
  if (place >= pager.bounds[1]) [upper, lower] = [0, forward ? 0 : lower];
  if (place <= pager.bounds[0]) [lower, upper] = [0, forward ? upper : 0];
  return { lower, upper, forward };
}

/** How far the spring goes to the page bound where the pager snaps. */
export function pagerBound(fact, rule, layout, place, speed) {
  const { pager, density } = layout;
  const { lower, upper, forward } = boundsAround(pager, layout.points, place, speed);
  const ahead = pager.rtl ? !forward : forward;
  if (Math.abs(speed) >= rule.minFlingDp * density) return speed > 0 ? upper : lower;
  const dragged = pager.pageSize === 0 ? 0 : pager.drag / pager.pageSize;
  const over = dragged - Math.trunc(dragged);
  const threshold = numberOf(fact.platform, fact.arguments?.[rule.positional] ?? rule.positionalDefault, rule.positional);
  if (Math.abs(over) > threshold) return ahead ? upper : lower;
  const left = Math.min(POSITION_DP * density, pager.pageSize / 2) / pager.pageSize;
  if (Math.abs(dragged) >= Math.abs(left)) return ahead ? lower : upper;
  return Math.abs(lower) < Math.abs(upper) ? lower : upper;
}
