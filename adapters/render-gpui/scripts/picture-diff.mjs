// How two pictures of the same thing differ.

/// Marks the pixels of `a` that are outside what is around the same place in `b`.
function outside(a, b, limit, mark) {
  const { width, height } = a;
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      const at = y * width + x;
      const pa = at * a.channels;
      const pb = at * b.channels;
      let same = true;
      for (let c = 0; c < 3; c += 1) same &&= a.pixels[pa + c] === b.pixels[pb + c];
      if (same) continue;
      for (let c = 0; c < 3 && !mark[at]; c += 1) {
        let low = 255;
        let high = 0;
        for (let ny = Math.max(0, y - 1); ny <= Math.min(height - 1, y + 1); ny += 1) {
          for (let nx = Math.max(0, x - 1); nx <= Math.min(width - 1, x + 1); nx += 1) {
            const value = b.pixels[(ny * width + nx) * b.channels + c];
            low = Math.min(low, value);
            high = Math.max(high, value);
          }
        }
        const value = a.pixels[pa + c];
        if (value < low - limit || value > high + limit) mark[at] = 1;
      }
    }
  }
}

/// One byte for each pixel, set where the pictures differ by the rule of [`difference`].
export function marks(a, b, limit) {
  if (a.width !== b.width || a.height !== b.height) throw new Error("the sizes differ");
  const mark = new Uint8Array(a.width * a.height);
  outside(a, b, limit, mark);
  outside(b, a, limit, mark);
  return mark;
}

/// One byte for each pixel, set where the same pixel of both pictures differs by more than
/// `limit`: for pictures that show which pixels an edge covers, which [`marks`] lets go.
export function exactMarks(a, b, limit) {
  if (a.width !== b.width || a.height !== b.height) throw new Error("the sizes differ");
  const mark = new Uint8Array(a.width * a.height);
  for (let at = 0; at < mark.length; at += 1)
    for (let c = 0; c < 3; c += 1) if (Math.abs(a.pixels[at * a.channels + c] - b.pixels[at * b.channels + c]) > limit) mark[at] = 1;
  return mark;
}

/// The number of pixels that differ and where they are. A pixel differs when its color is more
/// than `limit` outside the range of the pixels next to it in the other picture, so
/// antialiasing does not count.
export function difference(dui, chrome, limit) {
  const mark = marks(dui, chrome, limit);
  let pixels = 0;
  let [left, top, right, bottom] = [dui.width, dui.height, -1, -1];
  mark.forEach((set, at) => {
    if (!set) return;
    const [x, y] = [at % dui.width, Math.floor(at / dui.width)];
    pixels += 1;
    [left, top] = [Math.min(left, x), Math.min(top, y)];
    [right, bottom] = [Math.max(right, x), Math.max(bottom, y)];
  });
  const text = pixels ? `${pixels} pixels in ${right - left + 1}x${bottom - top + 1} at ${left},${top}` : "";
  return { pixels, text };
}

/// Says of a pixel whether the window ends inside it or before it. A window whose `size` in points
/// is no whole number of pixels covers the last column or row of its picture only in part, and the
/// picture shows nothing in the rest. A size that is whole but for the last digits of its number
/// can have a column or row too many, with nothing in it at all.
export function windowEnd({ width, height, channels, pixels }, size, scale) {
  const broken = (length) => Math.abs(length * scale - Math.round(length * scale)) > 1e-3;
  const alpha = (x, y) => (channels < 4 ? 255 : pixels[(y * width + x) * channels + 3]);
  const isEmpty = (count, alphaAt) => Array.from({ length: count }, (_, at) => alphaAt(at)).every((one) => one === 0);
  const column = broken(size.width) || isEmpty(height, (y) => alpha(width - 1, y));
  const row = broken(size.height) || isEmpty(width, (x) => alpha(x, height - 1));
  return (x, y) => alpha(x, y) < 255 && ((column && x === width - 1) || (row && y === height - 1));
}

/// Names the pictures in which differing pixels past the window's end were left out, so that
/// the rule never hides one quietly.
export function reportSkipped(rows) {
  const touched = rows.filter((row) => row.skipped > 0);
  const lines = touched.map(({ id, scene, skipped }) => `past the window's end: ${id} (${scene}) ${skipped} px`);
  return [...lines, `${touched.length} pictures with differing pixels past the window's end, not counted`];
}

/// Names the measured cases of which the host's folder has no picture: nothing compared them.
export function reportWithoutPicture(ids) {
  return ids.length ? [`${ids.length} measured cases have no picture of the host and are not compared: ${ids.join(", ")}`] : [];
}

/// Names the pictures of the cases that show a known difference, and those whose difference is
/// gone, which the list of known differences must lose.
export function reportGaps(rows) {
  const known = rows.filter((row) => row.gap);
  const lines = known.map(({ id, scene, verdict, pixels, gap }) => (verdict === "equal" ? `known difference is gone: ${id} (${scene})` : `known difference of ${gap.of}: ${id} (${scene}) ${verdict}, ${pixels} px: ${gap.what}`));
  return known.length ? [...lines, `${known.length} pictures show a known difference, counted as what they are`] : [];
}

/// Whether a picture that has to show a known difference is equal.
export const gapsGone = (rows) => rows.some(({ gap, verdict }) => gap && verdict === "equal");
