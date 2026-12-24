// The image values of the generated cells: gradients and an archived picture. The cell
// derivation probes the model validator with them, and the generator writes them.
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { inflateSync } from "node:zlib";
import type { Json } from "./cells.js";

/** The image forms a cell can test. */
export const IMAGE_FORMS = ["linearGradient", "radialGradient", "conicGradient", "url"];

export const CELL_IMAGES_DIR = resolve(import.meta.dirname, "../fixtures/cell-images");
const CELL_IMAGE = "cell-triangle.png";

const percent = (value: number) => ({ value, unit: "percent" });
const stop = (color: string, at: number) => ({ color, start: percent(at) });
const center = { x: { alignment: 0.5 }, y: { alignment: 0.5 } };

/** The alpha bytes of a PNG with 8-bit RGBA rows that all use filter 0, as the cell picture. */
function pngAlpha(bytes: Buffer): { width: number; height: number; alpha: Buffer } {
  let offset = 8;
  let width = 0;
  let height = 0;
  const data: Buffer[] = [];
  while (offset < bytes.length) {
    const length = bytes.readUInt32BE(offset);
    const type = bytes.toString("latin1", offset + 4, offset + 8);
    const body = bytes.subarray(offset + 8, offset + 8 + length);
    if (type === "IHDR") {
      [width, height] = [body.readUInt32BE(0), body.readUInt32BE(4)];
      if (body[8] !== 8 || body[9] !== 6) throw new Error("the cell picture is not 8-bit RGBA");
    } else if (type === "IDAT") data.push(body);
    offset += 12 + length;
  }
  const raw = inflateSync(Buffer.concat(data));
  const alpha = Buffer.alloc(width * height);
  for (let y = 0; y < height; y++) {
    const row = y * (width * 4 + 1);
    if (raw[row] !== 0) throw new Error("the cell picture's rows must use filter 0");
    for (let x = 0; x < width; x++) alpha[y * width + x] = raw[row + 1 + x * 4 + 3];
  }
  return { width, height, alpha };
}

/** The archived asset of the cell picture, with the alpha its producer would give. */
export function cellImageReference(): Json {
  const bytes = readFileSync(resolve(CELL_IMAGES_DIR, CELL_IMAGE));
  const sha256 = createHash("sha256").update(bytes).digest("hex");
  const { width, height, alpha } = pngAlpha(bytes);
  return {
    kind: "asset",
    asset: `asset-${sha256}.png`,
    sha256,
    bytes: bytes.length,
    alpha: { width, height, values: alpha.toString("base64") },
  };
}

/** One example of each image form. */
export function imageCellValue(form: string): Json {
  switch (form) {
    case "linearGradient":
      return {
        kind: "image",
        paint: {
          kind: "linearGradient",
          angle: 90,
          stops: [stop("#000000", 40), stop("#00000000", 40)],
        },
      };
    case "radialGradient":
      return {
        kind: "image",
        paint: {
          kind: "radialGradient",
          shape: "circle",
          extent: "closestSide",
          center,
          stops: [stop("#000000", 100), stop("#00000000", 100)],
        },
      };
    case "conicGradient":
      return {
        kind: "image",
        paint: {
          kind: "conicGradient",
          fromAngle: 0,
          center,
          stops: [stop("#000000", 25), stop("#00000000", 25)],
        },
      };
    case "url":
      return {
        kind: "image",
        paint: { kind: "image", reference: cellImageReference() },
        intrinsicWidth: 70,
        intrinsicHeight: 70,
        intrinsicRatio: 1,
      };
    default:
      throw new Error(`unknown image form ${form}`);
  }
}
