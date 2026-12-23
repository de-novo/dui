// Writes rules/controls/android-material.v1.json, the look of Material Components for Android,
// from what the Android reference host recorded of the library's views. The table extends
// `material3` and holds only the kinds that the library draws otherwise; for the newer slider
// and progress and for the parts of a text field it starts from the entries of `compose`.
//
//   node scripts/platforms/android-material-look.mjs            compare with the recorded table
//   node scripts/platforms/android-material-look.mjs --write    write the table
import { fileURLToPath } from "node:url";
import { CONTROLS, GLYPHS } from "./android-material-look/controls.mjs";
import { colorsOf, textsOf } from "./android-material-look/tokens.mjs";
import { writeLook } from "./android-material-look/table.mjs";

export const DESIGN = {
  look: "android-material",
  from: { material3: "material3", compose: "compose", views: "android-views" },
  sources: {
    measured:
      "rules/controls/measured/android-material.v1.json (scripts/platforms/android-host --material: the library's own views, drawn by layoutlib)",
    drawn:
      "scripts/platforms/android-material-look/controls.mjs: plain geometry at the places the host shows",
  },
  colorsOf,
  textsOf,
  controls: CONTROLS,
  glyphs: GLYPHS,
};

if (process.argv[1] === fileURLToPath(import.meta.url)) writeLook(DESIGN);
