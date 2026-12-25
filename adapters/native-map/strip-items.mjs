// How wide the items of a strip are: a width for each, or as many of them as fill the strip.
export const stripActions = {
  // The width of a size, written as `[60, 30]` or `{width, height}`, as a number of the control.
  widthOf(found, size, { rule }) {
    const width = Array.isArray(size) ? size[0] : size?.width;
    if (!(width > 0)) return false;
    found.numbers[rule.widthOf] = width;
  },
  // The share of the strip that each item takes when `value` of them fill it.
  shareOf(found, value, { rule }) {
    if (!Number.isInteger(value) || value < 1) return false;
    found.numbers[rule.shareOf] = 1 / value;
  },
};
