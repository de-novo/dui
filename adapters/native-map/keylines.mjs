// The lengths of the items that a carousel of Material 3 shows while it rests at an item. Large
// items fill the room, and medium and small ones after them, or on both sides of them, show
// that more follows. Near an end the smaller ones stand on the side where items are left.
import { sixDecimals } from "./rounding.mjs";

/** A medium item gives or takes at most this share of its length, so that the large ones keep theirs. */
const GIVES = 0.1;
/** The least length of an item that the end of the carousel cuts off. */
const CUT = 10;
/** A cut item stays under this share of a large one, unless less than a fifth of it would be cut off. */
const CUT_SHARE = 0.85;
/** A carousel with small items has room for a large one this much longer than them. */
const HERO_SHARE = 1.25;

const within = (value, least, most) => Math.min(Math.max(value, least), most);
const down = (from, to) => Array.from({ length: Math.max(0, from - to + 1) }, (_, at) => from - at);

/** The lengths with these counts: first the small items give way, then the medium ones, then the large ones. */
function fitted({ large, medium, small }, { room, gap, wished, least, most }) {
  const free = room - (large + medium + small - 1) * gap;
  const smallLength = small ? within((free - large * wished.large - medium * wished.medium) / small, least, most) : 0;
  const share = (free - (small + medium / 2) * smallLength) / (large + medium / 2);
  const middle = (share + smallLength) / 2;
  const missing = medium ? (wished.large - share) * large : 0;
  const given = Math.sign(missing) * Math.min(Math.abs(missing), middle * GIVES * medium);
  return { large, medium, small, lengths: { large: share + given / large, medium: medium ? middle - given / medium : 0, small: smallLength } };
}

const isOrdered = ({ medium, small, lengths }) => {
  if (!small) return true;
  return lengths.large > (medium ? lengths.medium : lengths.small) && (!medium || lengths.medium > lengths.small);
};

/** The counts whose large items come closest to the wish; an earlier choice counts for more. */
function closest(choices, about) {
  const costs = choices.map((counts, at) => {
    const one = fitted(counts, about);
    return { one, cost: isOrdered(one) ? Math.abs(about.wished.large - one.lengths.large) * (at + 1) : Infinity };
  });
  return costs.reduce((best, next) => (next.cost < best.cost ? next : best)).one;
}

const choicesOf = (larges, mediums, smalls) => larges.flatMap((large) => mediums.flatMap((medium) => smalls.map((small) => ({ large, medium, small }))));

function browsed({ room, gap, wish, least, most, count }) {
  const large = Math.min(wish, room);
  const small = within(large / 3, least, most);
  const about = { room, gap, least, most, wished: { large, medium: (large + small) / 2 } };
  const smalls = room < least * 2 ? 0 : 1;
  const larges = down(Math.ceil(room / large), Math.max(1, Math.floor((room - about.wished.medium - most * smalls) / large)));
  const best = closest(choicesOf(larges, [1, 0], [smalls]), about);
  const surplus = best.large + best.medium + best.small - count;
  // Without enough items the small one goes; a medium one stays, so that the large ones do not fill the room.
  return surplus > 0 ? closest(choicesOf(larges, [best.medium], [Math.max(0, best.small - surplus)]), about) : best;
}

function centered({ room, gap, wish = room, least, most, count }) {
  const large = Math.min(wish, room);
  const isCentered = count >= 3;
  const wanted = count <= 1 ? 0 : isCentered ? 2 : 1;
  const small = room < least * (wanted + HERO_SHARE) ? 0 : wanted;
  const larges = down(Math.ceil(room / large), Math.max(1, Math.floor((room - least * small) / large)));
  const best = closest(choicesOf(larges, [0], [small]), { room, gap, least, most, wished: { large, medium: 0 } });
  return { ...best, before: isCentered && count >= best.large + best.small ? best.small / 2 : 0 };
}

/** Items of one length, of which the last one is cut off by the end of the carousel. */
function uncontained({ room, gap, wish }) {
  const length = Math.min(wish + gap, room);
  const large = Math.max(1, Math.floor(room / length));
  const left = room - large * length;
  const cut = Math.max(left * 1.5, CUT);
  const medium = cut > length * CUT_SHARE ? Math.min(Math.max(length * CUT_SHARE, left * 1.2), length) : cut;
  return { large, medium: left > 0 ? 1 : 0, small: 0, lengths: { large: length, medium, small: 0 } };
}

const FORMS = { browsed, centered, uncontained };

/** How many of the smaller items stand before the large ones while the carousel rests at `current`. */
function smallerBefore({ count, current, large, others, before }) {
  if (count > large && current >= count - 1 - (others - before)) return Math.min(others, others - (count - 1 - current));
  return Math.min(before, current);
}

/** What the carousel shows at rest: the index of the first item, the lengths of the items from it on, the length that
 * an item has inside its cut, and whether the last one stands at the end of the carousel. */
export function restingItems(form, { room, gap, wish, least, most, count, current, padding = { start: 0, end: 0 } }) {
  const { large, medium, small, lengths, before: usual = 0 } = FORMS[form]({ room, gap, wish, least, most, count });
  const others = medium + small;
  const shown = large + others;
  const at = Math.min(current, count - 1);
  const before = smallerBefore({ count, current: at, large, others, before: usual });
  const isLast = count > large && at === count - 1;
  const smaller = [...Array(small).fill(lengths.small), ...Array(medium).fill(lengths.medium)];
  const row = [...smaller.slice(0, before), ...Array(large).fill(lengths.large), ...smaller.slice(before).reverse()];
  const kept = at === 0 ? padding.start : isLast ? padding.end : 0;
  const first = isLast ? Math.max(0, count - shown) : within(at - before, 0, Math.max(0, count - shown));
  return {
    first,
    lengths: row.slice(0, count - first).map((length) => sixDecimals(length - kept / shown)),
    whole: sixDecimals(lengths.large),
    isAtEnd: isLast,
    padding: { start: at === 0 ? padding.start : 0, end: isLast ? padding.end : 0 },
  };
}
