// What a picture may not count as, however few of its pixels differ: a part of it that is wrong as a
// whole, a text with another number of lines or far from its place, a fill of a slightly other
// color, and a variant that the look does not know.
import type { Heights, Place } from "./picture-heights.mts";
import { SOLID_POINTS, type FaintFill } from "./picture-solids.mts";

export type Verdict = "equal" | "near" | "different" | "limited";

export interface Found {
  /** The side in points of the largest square that differs. */
  solid: number;
  heights: Heights;
  /** The texts that are not found near their places. */
  lost: Place[];
  faintFill?: FaintFill;
  /** What the look leaves open. */
  open: string[];
}

/** What dui says when a control has a variant that its look has no word for (`draw.rs`). */
const UNDESCRIBED = /^The look does not describe the variant /;
/** The same of a size, which changes no verdict and is counted only. */
const UNSIZED = /^The look does not describe the size /;

/** Whether the look does not describe the size of the control. */
export const isUnsized = (open: string[]) => open.some((what) => UNSIZED.test(what));

/** The verdict of a comparison after the rules that only make it worse; `verdict` is what the number
 * of pixels says. A variant that no look describes is drawn like the plain control, so that its
 * picture is right by chance. */
export function strictVerdict(
  verdict: Verdict,
  { solid, heights, lost, faintFill, open }: Found,
): Verdict {
  if (verdict === "different" || heights.other.length || lost.length || solid >= SOLID_POINTS)
    return "different";
  if (open.some((what) => UNDESCRIBED.test(what))) return "limited";
  return verdict === "equal" && faintFill?.isFault ? "near" : verdict;
}

interface Row extends Partial<Found> {
  id: string;
  scene: string;
}

/** The lines and numbers of a comparison that these rules add to its report. */
export function reportStrict(rows: Row[], host: string): string[] {
  const named = (list: (row: Row) => string[]) =>
    rows.flatMap((row) => list(row).map((what) => `${host} ${row.id} (${row.scene}) ${what}`));
  const lost = named((row) =>
    (row.lost ?? []).map(({ text }) => `"${text}": not found near its place`),
  );
  const heights = named((row) =>
    (row.heights?.other ?? []).map(
      ({ text, ours, host: theirs }) =>
        `"${text}": another number of lines (${ours} px high, the host's ${theirs})`,
    ),
  );
  const solids = named(({ solid = 0 }) =>
    solid >= SOLID_POINTS ? [`a square of ${solid} pt differs`] : [],
  );
  const fills = named(({ faintFill: fill }) =>
    fill
      ? [
          `faint fill: a square of ${fill.side} pt at ${fill.x},${fill.y} is over ${fill.over} steps off`,
        ]
      : [],
  );
  const faults = rows.filter((row) => row.faintFill?.isFault).length;
  return [
    ...lost,
    ...heights,
    ...solids,
    ...fills,
    `${lost.length} texts not found near their places, ${heights.length} with another number of lines, ${solids.length} solid parts that differ`,
    `${faults} faint fills, ${fills.length - faults} more by few steps, which change no verdict`,
    `${rows.filter(({ open }) => isUnsized(open ?? [])).length} pictures of a size that the look does not describe`,
  ];
}
