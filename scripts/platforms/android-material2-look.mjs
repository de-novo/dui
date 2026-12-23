// Writes rules/controls/android-material2.v1.json, the look of Material Components for Android in
// its design before Material 3 (the styles `Widget.MaterialComponents.*`), from what the Android
// reference host recorded of the library's views. The table extends `material3`; where a shape is
// that of the newer design or of the framework, it starts from the entry of that look.
//
//   node scripts/platforms/android-material2-look.mjs            compare with the recorded table
//   node scripts/platforms/android-material2-look.mjs --write    write the table
import { fileURLToPath } from "node:url";
import { CONTROLS, GLYPHS } from "./android-material2-look/controls.mjs";
import { colorsOf, textsOf } from "./android-material2-look/tokens.mjs";
import { writeLook } from "./android-material-look/table.mjs";

export const DESIGN = {
  look: "android-material2",
  name: ", the design before Material 3",
  from: {
    material3: "material3",
    newer: "android-material",
    compose: "compose",
    views: "android-views",
  },
  sources: {
    measured:
      "rules/controls/measured/android-material2.v1.json (scripts/platforms/android-host --material --older: the library's own views, drawn by layoutlib)",
    drawn:
      "scripts/platforms/android-material2-look/controls.mjs: plain geometry at the places the host shows",
    resources:
      "The styles of Material Components for Android 1.14.0 (Apache-2.0): TextAppearance.MaterialComponents.Badge",
  },
  colorsOf,
  textsOf,
  controls: CONTROLS,
  glyphs: GLYPHS,
};

if (process.argv[1] === fileURLToPath(import.meta.url)) writeLook(DESIGN);
