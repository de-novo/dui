// The text that a clock of Android writes: a format of the app with the time on show, or the time
// that has passed. `clocks` of rules/input/content says which class writes which of the two. The
// letters of a format are those of android.text.format.DateFormat.
import { dateOf, secondsOf } from "./calendar-values.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const pad = (number, digits) => String(number).padStart(digits, "0");
const LOCALE = "en-US";
const isInstant = (time) => typeof time === "number" || /(Z|[+-]\d\d:?\d\d)$/.test(time);

/** One part of a date in a language, such as the short name of its month. */
function partOf(date, locale, type, options) {
  const parts = new Intl.DateTimeFormat(locale, { timeZone: "UTC", ...options }).formatToParts(date);
  return parts.find((part) => part.type === type)?.value ?? "";
}

const widthOf = (count) => ({ 4: "long", 5: "narrow" })[count] ?? "short";
/** The name of a month as it stands in a date (M), or alone (L). */
function monthOf(date, locale, count, isAlone) {
  if (count < 3 || count > 5) return pad(date.getUTCMonth() + 1, count);
  return partOf(date, locale, "month", { month: widthOf(count), ...(isAlone ? {} : { day: "numeric" }) });
}
const period = (date, locale) => partOf(date, locale, "dayPeriod", { hour: "numeric", hourCycle: "h12" });

const LETTERS = {
  a: period,
  A: period,
  d: (date, _, count) => pad(date.getUTCDate(), count),
  E: (date, locale, count) => partOf(date, locale, "weekday", { weekday: widthOf(count), day: "numeric" }),
  c: (date, locale, count) => partOf(date, locale, "weekday", { weekday: widthOf(count) }),
  h: (date, _, count) => pad(date.getUTCHours() % 12 || 12, count),
  K: (date, _, count) => pad(date.getUTCHours() % 12, count),
  H: (date, _, count) => pad(date.getUTCHours(), count),
  // Android reads `k` as `H`.
  k: (date, _, count) => pad(date.getUTCHours(), count),
  M: (date, locale, count) => monthOf(date, locale, count, false),
  L: (date, locale, count) => monthOf(date, locale, count, true),
  m: (date, _, count) => pad(date.getUTCMinutes(), count),
  s: (date, _, count) => pad(date.getUTCSeconds(), count),
  y: (date, _, count) => (count <= 2 ? pad(date.getUTCFullYear() % 100, 2) : String(date.getUTCFullYear())),
};

/** A format with the values of a date. Text in quotes stays, and '' is a quote. A format with the
 * name of a time zone (z) gives nothing, as that needs the zone. */
export function formatted(format, date, locale = LOCALE) {
  const pieces = format.match(/''|'(?:[^']|'')*'?|([A-Za-z])\1*|[^A-Za-z']+/g) ?? [];
  if (pieces.some((piece) => piece.startsWith("z"))) return;
  const write = (piece) => {
    if (piece === "''") return "'";
    if (piece.startsWith("'")) return piece.slice(1).replace(/'$/, "").replaceAll("''", "'");
    return own(LETTERS, piece[0])?.(date, locale, piece.length) ?? piece;
  };
  return pieces.map(write).join("");
}

/** The usual time of a language, with the hours of one of the two clocks. */
const usualTime = (date, locale, is24Hour) =>
  new Intl.DateTimeFormat(locale, { timeZone: "UTC", hour: "numeric", minute: "2-digit", hourCycle: is24Hour ? "h23" : "h12" }).format(date).replaceAll("\u202f", " ");

/** The time of day, in the format of the clock that the user has chosen. */
function timeOfDay(rule, args, locale) {
  const time = own(args, rule.time);
  const zone = own(args, rule.zone);
  if (time === undefined) return { reason: "the time on show" };
  // A time as it stands on a clock belongs to no zone, so it cannot move to another.
  if (zone != null && !isInstant(time)) return { reason: `the instant on show, which ${rule.zone} needs` };
  const date = dateOf(time, zone ?? undefined);
  if (!date) return { reason: "a time that can be read" };
  const formats = [rule.twelve, rule.twentyFour].map((name) => own(args, name));
  const is24Hour = own(args, rule.is24Hour);
  if (is24Hour === undefined && (formats[0] == null || formats[0] !== formats[1])) return { reason: `whether the device has a 24-hour clock (${rule.is24Hour})` };
  const [wanted, other] = is24Hour ? formats.toReversed() : formats;
  // A format that the app has set to null leaves the place to the other one.
  const format = wanted === null ? other : wanted;
  const text = format == null ? usualTime(date, locale ?? LOCALE, is24Hour) : formatted(format, date, locale);
  return text === undefined ? { reason: "the name of the time zone" } : { text };
}

/** The time that has passed, "MM:SS" or "H:MM:SS", in the place of the first %s of the format. */
function elapsed(rule, args) {
  const seconds = Math.trunc(secondsOf(own(args, rule.elapsed) ?? 0));
  if (!Number.isFinite(seconds)) return { reason: "a time that can be read" };
  const all = Math.abs(seconds);
  const [hours, minutes] = [Math.trunc(all / 3600), Math.trunc((all % 3600) / 60)];
  const shown = hours ? `${hours}:${pad(minutes, 2)}:${pad(all % 60, 2)}` : `${pad(minutes, 2)}:${pad(all % 60, 2)}`;
  const text = seconds < 0 ? `\u2212${shown}` : shown;
  return { text: own(args, rule.format)?.replace("%s", () => text) ?? text };
}

const WRITERS = { timeOfDay, elapsed };

/** The clock with the text that it writes, which nothing of its own gives. */
export function withClockText(rules, node, locale) {
  const rule = own(rules, node.type?.split(".").at(-1));
  if (!rule) return node;
  const { writes, ...names } = rule;
  const { text, reason } = WRITERS[writes](names, node.arguments, locale?.replaceAll("_", "-"));
  const read = Object.values(names);
  const rest = Object.fromEntries(Object.entries(node.arguments ?? {}).filter(([name]) => !read.includes(name)));
  if (reason) return { ...node, arguments: rest, unknown: `The text of ${node.type} depends on ${reason}` };
  return { ...node, arguments: { ...rest, text } };
}
