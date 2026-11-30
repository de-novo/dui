import { createHash } from "node:crypto";

export const CARD_WIDTH = 390;
export const CARD_HEIGHT = 844;
export const VIEW_WIDTH = CARD_WIDTH * 2;
export const VIEW_HEIGHT = CARD_HEIGHT;
export const SAMPLE_Y = 12;

export function cardIndex(screen) {
  if (screen === "Alpha") return 0;
  if (screen === "Beta") return 1;
  throw Error(`unknown screen ${screen}`);
}

function pixelOffset(image, card, x, sampleY) {
  if (image.width !== VIEW_WIDTH) throw Error(`expected width ${VIEW_WIDTH}, got ${image.width}`);
  if (sampleY < 0 || sampleY >= image.height) throw Error(`sample y ${sampleY} outside ${image.height}`);
  if (x < 0 || x >= CARD_WIDTH) throw Error(`sample x ${x} outside a card`);
  return (sampleY * image.width + card * CARD_WIDTH + x) * 4;
}

export function pixel(image, card, x, sampleY = 0) {
  const offset = pixelOffset(image, card, x, sampleY);
  return [image.data[offset], image.data[offset + 1], image.data[offset + 2], image.data[offset + 3]];
}

export function rowHash(image, card, sampleY = 0) {
  const start = pixelOffset(image, card, 0, sampleY);
  return createHash("sha256").update(image.data.subarray(start, start + CARD_WIDTH * 4)).digest("hex");
}

function same(actual, expected) {
  return actual[0] === expected[0] && actual[1] === expected[1] && actual[2] === expected[2] && actual[3] === expected[3];
}

// Exact interior/paper match. Adjacent widths disagree on the pixel at width-1.
// Colors are learned from the setup frame and then pinned for the session.
export function matchWidth(image, card, width, colors, sampleY = 0) {
  if (!Number.isInteger(width) || width < 2 || width >= CARD_WIDTH) {
    return { ok: false, reason: "width out of range", width };
  }
  let interiorMismatch = 0;
  let paperMismatch = 0;
  for (let x = 0; x < width; x++) {
    if (!same(pixel(image, card, x, sampleY), colors.interior)) interiorMismatch++;
  }
  for (let x = width; x < CARD_WIDTH; x++) {
    if (!same(pixel(image, card, x, sampleY), colors.paper)) paperMismatch++;
  }
  return {
    ok: interiorMismatch === 0 && paperMismatch === 0,
    interiorMismatch,
    paperMismatch,
    edge: pixel(image, card, width - 1, sampleY),
    outside: pixel(image, card, width, sampleY),
    width,
  };
}

export function redProfile(image, card, sampleY = 0, count = 120) {
  const values = [];
  for (let x = 0; x < count; x++) values.push(pixel(image, card, x, sampleY)[0]);
  return values;
}
