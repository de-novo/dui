// Colors as text.

const byte = (n) =>
  Math.round(Math.min(255, Math.max(0, n)))
    .toString(16)
    .padStart(2, "0");

/** A recorded color, four numbers up to 255 or a hex text, as `#rrggbbaa`. */
export function color(value) {
  if (Array.isArray(value) && value.length === 4 && value.every(Number.isFinite))
    return "#" + value.map(byte).join("");
  if (typeof value === "string" && /^#[0-9a-f]{6}([0-9a-f]{2})?$/i.test(value))
    return (value.length === 7 ? value + "ff" : value).toLowerCase();
  return undefined;
}
