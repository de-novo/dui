// The clip shapes the scenes write, and the one example of each form the cells test.
import { formValue, type Json } from "./cells.js";

export function bareLength(value: number, unit = "px"): Json {
  return { value, unit };
}

export function clip(shapeValue: Json, referenceBox?: string): Json {
  return {
    kind: "clipShape",
    clips: [{ shape: shapeValue, ...(referenceBox ? { referenceBox } : {}) }],
  };
}

export const clipShapeCellValue = (form: string): Json => formValue("clipShapes", form);
