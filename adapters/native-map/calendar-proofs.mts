// Test transport for live Node dates, Intl, callbacks and the installed
// native-map Wasm module. Rust supplies every input and checks every reply.
import { readFileSync } from "node:fs";
import { calendarFacts, calendarOf, isCalendarValue } from "./calendar-values.mts";
import { closedDays, dateIn, dateOf, secondsOf, yearsOf } from "./calendar-host.mts";
import {
  daysAround,
  daysOf,
  decorationsOf,
  following,
  weekOf,
  weekStartOf,
  weekdayNames,
} from "./calendar-interop.mts";
import { numbersAround, wheelsOf } from "./wheel-rows.mts";
import { controlTree } from "./controls.mjs";
import { convertWidget } from "../../scripts/platforms/input-proofs.mjs";

const api = {
  calendarFacts,
  calendarOf,
  isCalendarValue,
  closedDays,
  dateIn,
  dateOf,
  secondsOf,
  yearsOf,
  daysAround,
  daysOf,
  decorationsOf,
  following,
  weekOf,
  weekStartOf,
  weekdayNames,
  numbersAround,
  wheelsOf,
  controlTree,
  convertWidget,
};
type Query = [keyof typeof api, unknown[]];
const batch: Query[] = JSON.parse(readFileSync(0, "utf8"), (_, v) => {
  if (v?.$date !== undefined) return new Date(v.$date);
  if (v?.$intl) return new Intl.DateTimeFormat(v.$intl, { timeZone: "UTC" });
  if (v?.$callback) return () => v.$callback;
  if (v?.$number === "infinity") return Infinity;
  return v;
});
const replies = batch.map(([name, args]) => {
  const value = Reflect.apply(api[name], undefined, args);
  return value === undefined ? { $undefined: true } : value;
});
process.stdout.write(JSON.stringify(replies));
