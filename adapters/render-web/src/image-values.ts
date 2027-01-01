// The image values of the generated cells: gradients and an archived picture.
import { resolve } from "node:path";
import { adapterRoot, formValue, type Json } from "./cells.js";

export const CELL_IMAGES_DIR = resolve(adapterRoot, "fixtures/cell-images");

/** The archived asset of the cell picture, with the alpha its producer would give. */
export const cellImageReference = (): Json => imageCellValue("url").paint.reference;

/** One example of each image form. */
export const imageCellValue = (form: string): Json => formValue("images", form);
