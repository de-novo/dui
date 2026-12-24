// The days that the app's own code does not allow in a calendar. The caller runs the code for the
// days on show and gives what it returned for each, by the date (`{ result: { "2026-12-25": false } }`),
// and for the years in the same way. Code that the app does not have allows every day.
import { returned } from "./callback-results.mjs";

const DAY = 86_400_000;
const lastName = (name) => (typeof name === "string" ? name.split(".").at(-1) : undefined);

const isAnswers = (value) => !!value && typeof value === "object" && !Array.isArray(value) && Object.values(value).every((one) => typeof one === "boolean");

/** What the code of `days` and `years` returned. `undefined` when the facts do not have it all. */
export function allowedDays(value) {
  if (value === null || lastName(value) === "AllDates") return {};
  const { isSelectableDate: days, isSelectableYear: years } = value?.arguments ?? {};
  if (days === undefined && years === undefined) return;
  const answers = [days, years].map((code) => (code === undefined ? {} : returned(code)));
  return answers.every(isAnswers) ? { days: days && answers[0], years: years && answers[1] } : undefined;
}

/** The numbers of the days of the month on show that are not allowed, `closed`, `closed-2` and so
 * on, counted from 0. `undefined` when the code was not run for each of them. */
export function closedDays({ allowed: { days, years } = {}, shown }) {
  const [year, month] = [shown.getUTCFullYear(), shown.getUTCMonth()];
  const [start, next] = [Date.UTC(year, month, 1), Date.UTC(year, month + 1, 1)];
  const isOpenYear = years ? years[year] : true;
  if (isOpenYear === undefined) return;
  const answers = Array.from({ length: (next - start) / DAY }, (_, at) => isOpenYear && (days ? days[new Date(start + at * DAY).toISOString().slice(0, 10)] : true));
  if (answers.includes(undefined)) return;
  const closed = answers.flatMap((isOpen, at) => (isOpen ? [] : [at]));
  return Object.fromEntries(closed.map((day, at) => [at ? `closed-${at + 1}` : "closed", day]));
}
