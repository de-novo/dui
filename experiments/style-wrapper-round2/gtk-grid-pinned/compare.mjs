export const CHANNEL_THRESHOLD = 20;

export function diffBox(left, right, threshold = CHANNEL_THRESHOLD) {
  if (!left || !right || left.width !== right.width || left.height !== right.height) {
    return {
      ok: false,
      code: 'size-mismatch',
      left: left ? { width: left.width, height: left.height } : null,
      right: right ? { width: right.width, height: right.height } : null,
    };
  }
  let overThreshold = 0;
  let maxChannel = 0;
  let minX = Infinity;
  let minY = Infinity;
  let maxX = -1;
  let maxY = -1;
  const { width, height, rgba } = left;
  const other = right.rgba;
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      const index = (y * width + x) * 4;
      const delta = Math.max(
        Math.abs(rgba[index] - other[index]),
        Math.abs(rgba[index + 1] - other[index + 1]),
        Math.abs(rgba[index + 2] - other[index + 2]),
      );
      if (delta > maxChannel) maxChannel = delta;
      if (delta > threshold) {
        overThreshold += 1;
        if (x < minX) minX = x;
        if (y < minY) minY = y;
        if (x > maxX) maxX = x;
        if (y > maxY) maxY = y;
      }
    }
  }
  const box = overThreshold > 0
    ? { x: minX, y: minY, width: maxX - minX + 1, height: maxY - minY + 1 }
    : null;
  return {
    ok: true,
    sampleCount: width * height,
    overThreshold,
    maxChannel,
    threshold,
    box,
    nonzero: Boolean(box && box.width > 0 && box.height > 0 && overThreshold > 0),
  };
}

export function expectTexture(image, logicalWidth, logicalHeight, scale) {
  return image.width === logicalWidth * scale && image.height === logicalHeight * scale;
}
