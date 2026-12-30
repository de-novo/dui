// The image values of the generated cells: gradients and an archived picture.
import { resolve } from "node:path";
import { adapterRoot, askModel, type Json } from "./cells.js";

export const CELL_IMAGES_DIR = resolve(adapterRoot, "fixtures/cell-images");

let images: Json | undefined;

/** One example of an image form, a copy the caller may change. */
export function imageCellValue(form: string): Json {
  images ??= askModel("images").images as Json;
  const value = images[form];
  if (!value) throw new Error(`no image form ${form}`);
  return structuredClone(value) as Json;
}

/** The archived asset of the cell picture, with the alpha its producer would give. */
export const cellImageReference = (): Json => imageCellValue("url").paint.reference;
