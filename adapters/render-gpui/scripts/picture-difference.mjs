// How far two pictures of the same size differ, without counting antialiasing.

/// The pixels of `a` that are outside what is around the same place in `b`.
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

/// The pixels of either picture that are more than `limit` outside the range of the pixels
/// next to the same place in the other, and the box around them.
export function differingPixels(a, b, limit) {
  const mark = new Uint8Array(a.width * a.height);
  outside(a, b, limit, mark);
  outside(b, a, limit, mark);
  let pixels = 0;
  let [left, top, right, bottom] = [a.width, a.height, -1, -1];
  mark.forEach((set, at) => {
    if (!set) return;
    const [x, y] = [at % a.width, Math.floor(at / a.width)];
    pixels += 1;
    [left, top] = [Math.min(left, x), Math.min(top, y)];
    [right, bottom] = [Math.max(right, x), Math.max(bottom, y)];
  });
  return { pixels, left, top, right, bottom };
}
