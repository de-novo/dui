// The numbers that a control writes itself, in the digits of the app's language: the days of a
// calendar and the hours around a clock. A look has the numbers in Latin digits, each in a slot
// of its own (`day-12`, `dial-00`), so only a language with other digits fills them.

/** A text with its digits in the numbering system that has `zero` as its first digit. */
export function inDigits(text, zero = "0") {
  const first = zero.codePointAt(0);
  return String(text).replace(/\d/g, (digit) => String.fromCodePoint(first + Number(digit)));
}

const upTo = (last, first = 1) => Array.from({ length: Math.max(0, last - first + 1) }, (_, at) => String(first + at));

/** The days of a month with `days` of them. */
export const dayNumbers = (days, zero) => Object.fromEntries(upTo(days).map((day) => [`day-${day}`, [inDigits(day, zero)]]));

/** The hours around a clock. That of 24 hours writes its first one with two digits. */
export const dialNumbers = (is24Hour, zero) =>
  Object.fromEntries((is24Hour ? ["00", ...upTo(23)] : upTo(12)).map((hour) => [`dial-${hour}`, [inDigits(hour, zero)]]));
