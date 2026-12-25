// Node supplies ICU and Date data for the proof tools. Each request holds
// all the inputs Rust needs, including the instant and time zone.
import { transfer } from "./inputs.mts";
import { changeRules } from "./content.mts";

type Data = Record<string, unknown>;
type Query = [string, string, number | string | number[], Intl.DateTimeFormatOptions | number];
function answer(key: string) {
  const [op, tag, value, options] = JSON.parse(key) as Query;
  switch (op) {
    case "parse":
      return Date.parse(String(value));
    case "locale": {
      const locale = new Intl.Locale(tag) as Intl.Locale & {
        getWeekInfo?: () => { firstDay: number };
        weekInfo?: { firstDay: number };
      };
      return {
        language: locale.language,
        region: locale.maximize().region,
        firstDay: (locale.getWeekInfo?.() ?? locale.weekInfo)?.firstDay,
      };
    }
    case "plural":
      return new Intl.PluralRules(tag).select(Number(value));
    case "upper":
      return String(value).toLocaleUpperCase(tag);
    case "number":
      return new Intl.NumberFormat(tag, {
        minimumIntegerDigits: Number(options),
        useGrouping: false,
      }).format(Number(value));
    case "range":
    case "date": {
      const writer = new Intl.DateTimeFormat(tag, options as Intl.DateTimeFormatOptions);
      if (Array.isArray(value)) return { parts: writer.formatRangeToParts(value[0], value[1]) };
      const { hour12, hourCycle } = writer.resolvedOptions();
      return {
        hour12,
        hourCycle,
        text: writer.format(Number(value)),
        parts: writer.formatToParts(Number(value)),
      };
    }
    default:
      throw new Error("Unknown calendar data request");
  }
}
function run(calendar: string, input: object) {
  const answers: Data = {};
  for (;;) {
    const reply = transfer({ op: "widget", action: { calendar } }, { ...input, answers });
    if (!reply.requests) return reply;
    for (const key of reply.requests) {
      if (Object.hasOwn(answers, key)) throw new Error("Calendar input was not consumed");
      answers[key] = answer(key);
    }
  }
}

export const calendarFacts = (control: object, given: object) =>
  run("facts", { control, given }).result;
export const calendarOf = (control: object, given: object) => run("control", { control, given });
export const calendarParts = (key: string, value: unknown) => run("parts", { key, value }).result;
export const checkedParts = (key: string, value: unknown) => run("checked", { key, value }).result;
const date = (millis?: number) => (millis === undefined ? undefined : new Date(millis));
export const dateOf = (value: unknown, zone?: string) => date(run("date", { value, zone }).result);
export const dateIn = (value: string, writer: Intl.DateTimeFormat) =>
  date(run("entered", { value, parts: writer.formatToParts(0) }).result);

export function withDeviceParts(platform: string, view: object) {
  const { clocks, actionItems, startWindow } = changeRules(platform);
  return clocks || actionItems || startWindow ? run("device", { platform, view }).result : view;
}
