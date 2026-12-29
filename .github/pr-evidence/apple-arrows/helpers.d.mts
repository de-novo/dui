// Type the existing JavaScript helpers used by this standalone evidence harness.
import type { Picture } from "../../../adapters/render-gpui/scripts/pixels.mts";

declare module "../../../adapters/render-gpui/scripts/png.mjs" {
  function rgbaPixels(png: Picture): Buffer;
}
declare module "../../../adapters/render-gpui/scripts/platform-proofs.mjs" {
  function sameValueTries<T>(
    proven: Map<string, T>,
    wanted: Set<string>,
  ): { cell: string; form: string; proven: string; picture: T }[];
}
