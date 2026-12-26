// Core Image filters on a layer or a view of Apple, and the image that masks a material.
// Measured with `CARenderer` on macOS 26.5: a blend mode by its name (`multiplyBlendMode`)
// mixes the encoded colors, as the model's modes do. A filter object of the same mode mixes
// linear light, and so does every filter of a color; only what picks one of the two parts is
// the same in both. A Gaussian blur is as wide as the model's blur of that radius.
import { view } from "./appearance.mjs";

export const appleFilterRules = {
  layerBlend: view("layerBlend"),
  layerFilters: view("layerFilters"),
  imageMask: view("imageMask"),
};
