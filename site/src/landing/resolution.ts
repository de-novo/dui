// Chooses how many pixels the smoke draws: sharp on screens that keep up, fewer on slow ones.
const MAX_DEVICE_RATIO = 2;
const MAX_PIXELS = 5_000_000;
/** Longer than a frame at 30 fps, which phones use to save power. */
const SLOW_FRAME = 1 / 24;
const SLOW_FRAME_LIMIT = 30;
const MIN_QUALITY = 0.5;

export function createResolution() {
  let quality = 1;
  let slowFrames = 0;

  /** Canvas pixels per CSS pixel. */
  function ratio(width: number, height: number) {
    const sharp = Math.min(devicePixelRatio, MAX_DEVICE_RATIO) * quality;
    return Math.min(sharp, Math.sqrt(MAX_PIXELS / (width * height)));
  }

  /** Record a frame time in seconds. Returns true when the canvas should shrink. */
  function isTooSlow(elapsed: number) {
    slowFrames = elapsed > SLOW_FRAME ? slowFrames + 1 : Math.max(0, slowFrames - 1);
    if (slowFrames < SLOW_FRAME_LIMIT || quality <= MIN_QUALITY) return false;
    slowFrames = 0;
    quality = Math.max(MIN_QUALITY, quality * 0.75);
    return true;
  }

  return { ratio, isTooSlow };
}
