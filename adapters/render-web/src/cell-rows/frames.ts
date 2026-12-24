// Frames of embedded documents (CSS Sizing 4 §frame-sizing). Chrome 161 parses
// `frame-sizing` but never resizes a frame: an iframe whose document is larger than the
// default object size, or smaller, stays 300x150 with every value, also with the
// `responsive-embedded-sizing` meta in the embedded document and with the
// `ResponsiveIframes` feature switched on. dui draws what Chrome draws, so the value has
// no effect. Each cell proves that a frame keeps its size; should Chrome start to resize,
// its reference grows and the cell fails.
import { decl, length } from "../fixturelib.js";
import { el, plain, row, stage, target, type CellRow } from "./kit.js";

/**
 * The embedded document of the reference, painting nothing. Its content is smaller than
 * 300x150, so a frame it sized would show all four borders inside the compared stage.
 */
const LARGER_DOCUMENT =
  '<!doctype html><html style="overflow:hidden"><body style="margin:0">' +
  '<div style="width:120px;height:70px"></div></body></html>';
/** The size of that content, as a frame sized by it would be. */
const CONTENT = { width: 120, height: 70 };

function frameScene() {
  const frame = target(
    el("iframe", {
      display: "block",
      width: "auto",
      height: "auto",
      borderWidth: "4px",
      borderStyle: "solid",
      borderColor: "#0000aa",
    }),
  );
  // The guard of the cell: the baseline draws the frame its content would size.
  frame.baselineStyle = [
    decl("width", length(CONTENT.width)),
    decl("height", length(CONTENT.height)),
  ];
  return stage([frame]);
}

export function frameRows(): Record<string, CellRow> {
  return {
    embeddedContentSizing: row(
      {
        value: "content-height",
        contrast: "auto",
        keywordContrast: { auto: "content-width" },
        scene: frameScene,
        css: plain("frame-sizing"),
        attributes: () => ({ srcdoc: LARGER_DOCUMENT }),
        mapping:
          "Chrome 161 never resizes a frame by frame-sizing, so the value has no effect; the reference loads a larger document and keeps the default object size",
      },
      "frame-sizing",
    ),
  };
}
