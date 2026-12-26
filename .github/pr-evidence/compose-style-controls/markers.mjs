import assert from "node:assert/strict";

// Layoutlib supplied two 26sp lines inside the Android host's 8dp margin.
// Only consider the gutter before the first character. Use the zero-gap
// control to locate the end of the marker independently from GPUI.
export function ink(picture, scale, line) {
  const { pixels, width, channels } = picture;
  const columns = [];
  for (let x = 8 * scale; x < 28 * scale; x++) {
    const top = (8 + 26 * line) * scale;
    for (let y = top; y < top + 26 * scale; y++) {
      const at = (y * width + x) * channels;
      if ([0, 1, 2].some((c) => Math.abs(pixels[at + c] - pixels[c]) > 24)) {
        columns.push(x);
        break;
      }
    }
  }
  if (!columns.length) return null;
  assert.equal(columns.length, columns.at(-1) - columns[0] + 1, "disconnected marker");
  return { start: columns[0] / scale, end: (columns.at(-1) + 1) / scale };
}
export function verifyMarkers(g, pictures, reports, scale) {
  for (const line of [0, 1]) {
    const boxes = pictures.map((p) => ink(p, scale, line));
    const gap = g.property === "listMarkerGap";
    const edge = gap ? boxes[2].end : boxes[0].end + 5;
    assert.equal(edge, 28);
    for (const [i, box] of boxes.entries()) {
      const size = gap ? 5 : g.values[i] * 20;
      const space = gap ? g.values[i] * 20 : 5;
      assert.deepEqual(box, size ? { start: edge - space - size, end: edge - space } : null);
      if (!reports) continue;
      const { texts, boxes: layout } = reports[i];
      const id = "case." + line;
      const item = layout.find((b) => b.id === id);
      const bullet = layout.find((b) => b.id === id + "::marker");
      assert.equal(item?.textLines[0]?.style.font.size, g.size);
      assert.equal(texts.find((t) => t.node === id + "/text")?.x, edge);
      assert.equal(bullet?.width, size);
      assert.equal(bullet?.x, edge - space - size);
    }
  }
}
