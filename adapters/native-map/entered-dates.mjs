// The texts that a hand left in the fields of a dialog for a date or a time, once they were
// checked: what is wrong with them and which message says so. `entered` holds the texts in the
// order of the fields.
const isText = (value) => typeof value === "string";
const escaped = (text) => text.replaceAll(/[.*+?^${}()|[\]\\]/g, "\\$&");

/** The date a text names in the short numeric form of `writer`: its fields in their order, with
 * the same marks between them, and a day that is there. */
export function dateIn(text, writer) {
  const parts = writer.formatToParts(new Date(0));
  const pattern = parts.map(({ type, value }) => (type === "literal" ? escaped(value) : "(\\d+)")).join("");
  const found = new RegExp(`^${pattern}$`).exec(text.trim());
  if (!found) return;
  const fields = parts.filter(({ type }) => type !== "literal").map(({ type }, at) => [type, Number(found[at + 1])]);
  const { year, month, day } = Object.fromEntries(fields);
  const date = new Date(0);
  date.setUTCFullYear(year, month - 1, day);
  return year > 0 && date.getUTCMonth() === month - 1 && date.getUTCDate() === day ? date : undefined;
}

/** The facts of entered dates, one or the two ends of a range. The headline of a range follows
 * what was entered. That of a single date keeps the last date that passed. `undefined` when
 * every text passes: the dialog is gone then. */
function enteredDates({ entered, first, last, words, ...own }, writer) {
  const says = (name) => own[`${name}Error`] ?? words?.errors?.[name]?.();
  const dates = entered.map((text) => dateIn(text, writer));
  const messages = dates.map((date) => {
    if (!date) return says("format");
    if ((first && date < first) || (last && date > last)) return says("outside");
  });
  const failed = dates.map((date, at) => !date || messages[at] !== undefined);
  if (!failed.includes(true) && dates[0] > dates[1]) [failed[0], messages[0]] = [true, says("order")];
  if (!failed.includes(true)) return;
  const slots = {};
  const numbers = {};
  for (const [at, end] of ["", "-end"].slice(0, entered.length).entries()) {
    slots[`text${end}`] = [entered[at]];
    if (!failed[at]) continue;
    numbers[`error${end}`] = 1;
    if (messages[at] !== undefined) slots[`supporting-text${end}`] = [messages[at]];
  }
  return { slots, numbers, values: entered.length > 1 ? { selected: dates[0], end: dates[1] } : {} };
}

const isWithin = (text, least, most) => /^\d+$/.test(text) && Number(text) >= least && Number(text) <= most;

/** The facts of an entered hour and minute, which share one message. */
function enteredTime({ entered: [hour, minute], is24Hour, timeError, words }) {
  const isHour = is24Hour ? isWithin(hour, 0, 23) : isWithin(hour, 1, 12);
  const isMinute = isWithin(minute, 0, 59);
  if (isHour && isMinute) return;
  const message = timeError ?? words?.errors?.time?.();
  return {
    slots: { hour: [hour], minute: [minute], ...(message !== undefined && { "supporting-text": [message] }) },
    numbers: { ...(!isHour && { "hour-error": 1 }), ...(!isMinute && { "minute-error": 1 }) },
    values: {},
  };
}

/** What the fields show after `entered` was checked. `sort` is what they hold: `date`, `range`
 * or `time`. `undefined` when nothing of it stays on screen or the texts do not fit the fields. */
export function enteredFacts(sort, values, writer) {
  if (values.entered.length !== (sort === "date" ? 1 : 2)) return;
  return sort === "time" ? enteredTime(values) : enteredDates(values, writer);
}

/** The texts of `entered` as a list, from one text or several. */
export function enteredTexts(value) {
  const texts = [value].flat();
  return texts.length && texts.every(isText) ? texts : undefined;
}
