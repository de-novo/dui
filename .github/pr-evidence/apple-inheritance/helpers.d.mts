// These evidence-only callers use the single-element overload and PNG writer.
// Keep their declarations local to this directory.
import type { Node } from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
import type { convertElements } from "../../../scripts/platforms/convert.mjs";
import type { Fact } from "../apple-metrics/inputs.mts";

declare module "../../../adapters/render-gpui/scripts/png.mjs" {
  function writePng(file: string, width: number, height: number, pixels: Buffer): void;
}
declare module "../../../scripts/platforms/convert.mjs" {
  function convertElement(
    facts: Parameters<typeof convertElements>[0][number],
  ): ReturnType<typeof convertElements>[number];
}
declare module "../apple-metrics/inputs.mts" {
  function element(
    id: string,
    facts: Fact[],
    children?: Node[],
    rtl?: boolean,
  ): {
    kind: "element";
    id: string;
    tag: "div";
    location: typeof import("../../../adapters/render-gpui/scripts/picture-content.mjs").location;
    style: ReturnType<typeof convertElements>[number]["style"];
    children: Node[];
  };
}
