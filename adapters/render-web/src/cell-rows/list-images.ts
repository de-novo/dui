// List markers drawn from a picture (CSS Lists 3 §3.1 `list-style-image`). The marker
// stands inside the item, so the 70px test picture lands in the stage; a gradient marker
// takes Chrome's size for an image without one.
import { imageCellValue } from "../image-values.js";
import { imageShapeCss } from "./shape-images.js";
import { el, row, stage, target, type CellRow } from "./kit.js";

function listScene() {
  return stage(
    [
      el("ul", { marginTop: "0px", marginBottom: "0px", paddingStart: "8px" }, [
        target(el("li", { background: "#eeeeee", listStylePosition: "inside" }, "Item")),
        el("li", {}, "Next"),
      ]),
      // A text marker is drawn with the item's font, which the model must name.
    ],
    { fontFamily: "serif" },
  );
}

export function listImageRows(): Record<string, CellRow> {
  return {
    listStyleImage: row(
      {
        value: imageCellValue("url"),
        contrast: "none",
        keywordContrast: { none: imageCellValue("url") },
        scene: listScene,
        css: (value) => {
          if (value.kind === "keyword") return [`list-style-image: ${String(value.value)}`];
          const image = imageShapeCss(value);
          return image ? [`list-style-image: ${image}`] : [];
        },
        mapping:
          "reference page draws the model's list marker image as the CSS list-style-image of the same picture",
      },
      "list-style-image",
    ),
  };
}
