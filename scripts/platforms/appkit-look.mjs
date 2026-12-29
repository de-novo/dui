// Writes rules/controls/appkit.v1.json, the look of standard AppKit controls, from what the
// AppKit reference host recorded in rules/controls/measured/appkit.v1.json. A size, rect,
// font or system color comes from AppKit's own answer; a fill, corner or mark that AppKit
// does not answer comes from the host's picture and is cited as `measured`.
//
//   node scripts/platforms/appkit-look.mjs            compare with the recorded table
//   node scripts/platforms/appkit-look.mjs --write    write the table
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { CONTROLS } from "./appkit-look/controls.mjs";
import { LABEL, rounded } from "./appkit-look/rounding.mjs";
import { labelHeights, lineOf, typeset } from "./label-lines.mjs";
import { Facts } from "../../target/look-tools/look-facts.cjs";
import { throughGray } from "./appkit-look/paint.mjs";
import { withInactive } from "./appkit-look/shared.mjs";
import { SYSTEM_COLORS } from "./appkit-look/system-colors.mjs";

const path = (relative) => fileURLToPath(new URL(`../../${relative}`, import.meta.url));
const MEASURED = path("rules/controls/measured/appkit.v1.json");
const OUTPUT = path("rules/controls/appkit.v1.json");
const DOCS = "https://developer.apple.com/documentation/appkit/";

export const SOURCES = {
  measured: "rules/controls/measured/appkit.v1.json (scripts/platforms/appkit-host)",
  colors: `${DOCS}nscolor/ui_element_colors`,
  alert: `${DOCS}nsalert`,
  font: `${DOCS}nsfont/systemfontsize(for:)`,
  button: `${DOCS}nsbutton`,
  checkbox: `${DOCS}nsbutton/init(checkboxwithtitle:target:action:)`,
  radio: `${DOCS}nsbutton/init(radiobuttonwithtitle:target:action:)`,
  radioGroup: "https://developer.apple.com/documentation/swiftui/radiogrouppickerstyle",
  switch: `${DOCS}nsswitch`,
  menu: `${DOCS}nsmenu`,
  menuItem: `${DOCS}nsmenuitem`,
  menuPalette: `${DOCS}nsmenu/presentationstyle-swift.property`,
  popover: `${DOCS}nspopover`,
  scrollbar: `${DOCS}nsscroller`,
  slider: `${DOCS}nsslider`,
  progress: `${DOCS}nsprogressindicator`,
  level: `${DOCS}nslevelindicator`,
  levelTicks: "rules/controls/measured/appkit-level-ticks.json",
  field: `${DOCS}nstextfield`,
  form: "https://developer.apple.com/documentation/swiftui/form",
  iconLabel: "https://developer.apple.com/documentation/swiftui/label",
  popup: `${DOCS}nspopupbutton`,
  segmented: `${DOCS}nssegmentedcontrol`,
  "combo-button": `${DOCS}nscombobutton`,
  path: `${DOCS}nspathcontrol`,
  stepper: `${DOCS}nsstepper`,
  datePicker: `${DOCS}nsdatepicker`,
  textView: `${DOCS}nstextview`,
  search: `${DOCS}nssearchfield`,
  combo: `${DOCS}nscombobox`,
  // Preserve the recorded source label across the Rust migration.
  drawn: "scripts/platforms/shapes.mjs: plain geometry at the box, vertices and stroke the host measured; no symbol is copied",
  box: `${DOCS}nsbox`,
  row: `${DOCS}nstablerowview`,
  table: `${DOCS}nstableview/style-swift.enum`,
  list: "https://developer.apple.com/documentation/swiftui/list",
  section: "https://developer.apple.com/documentation/swiftui/section",
  disclosure: "https://developer.apple.com/documentation/swiftui/disclosuregroup",
  browser: `${DOCS}nsbrowser`,
  rules: `${DOCS}nsruleeditor`,
  scrubber: `${DOCS}nsscrubber`,
  ruler: `${DOCS}nsrulerview`,
  swipe: `${DOCS}nstableviewrowaction`,
  suggestions: `${DOCS}nstextsuggestionsdelegate`,
  touchBar: `${DOCS}nstouchbar`,
  colorWell: `${DOCS}nscolorwell`,
  colorPanel: `${DOCS}nscolorpanel`,
  drawer: `${DOCS}nsdrawer`,
  fontPanel: `${DOCS}nsfontpanel`,
  statusItem: `${DOCS}nsstatusitem`,
  find: `${DOCS}nstextview/usesfindbar`,
  sheet: "https://developer.apple.com/documentation/swiftui/view/sheet(ispresented:ondismiss:content:)",
  splitView: `${DOCS}nssplitview`,
  tabView: `${DOCS}nstabview`,
  image: `${DOCS}nsimageview/framestyle`,
  window: `${DOCS}nswindow`,
  bar: `${DOCS}nswindow/toolbarstyle-swift.property`,
  toolbar: `${DOCS}nstoolbaritem`,
  group: `${DOCS}nstoolbaritemgroup`,
};

/// The grays that show what is under them, each with the pictures over another ground that say so. An
/// inactive window draws the default button of an alert like the others.
const THROUGH = Object.fromEntries(["buttonFill", "defaultFillInactive"].map((token) => [token, [["alert-dialog", "action", "fill", "-inactive"], ["alert-dialog-stacked", "action", "fill", "-inactive"]]]));

export function table(measured) {
  const facts = new Facts(measured);
  const colors = {};
  for (const [token, name] of Object.entries(SYSTEM_COLORS)) {
    const { light, dark } = measured.colors[name];
    colors[token] = { light, dark, source: "colors" };
  }
  const controls = {};
  for (const [kind, build] of Object.entries(CONTROLS)) controls[kind] = rounded(kind, build(facts));
  // The builders have read every color; AppKit fills a selected row with the
  // unemphasized color while its window is inactive.
  const twins = { ...facts.inactive, selectedContent: "unemphasizedSelectedContent" };
  const heights = labelHeights(measured.cases);
  const line = (size) => lineOf(size, heights);
  for (const look of Object.values(controls)) look.root = typeset(withInactive(look.root, twins), line);
  for (const [token, proofs] of Object.entries(THROUGH)) throughGray(facts, token, colors.window, proofs);
  Object.assign(colors, facts.tokens);
  const font = measured.fonts.systemFontSize;
  return {
    schemaVersion: 1,
    look: "appkit",
    textUnit: "dp",
    base: { fontFamily: "system-ui", fontSize: font.regular, ...line(font.regular), fontWeight: 400, pixelSnapping: "half-down", textWidthRounding: LABEL },
    sources: SOURCES,
    colors: Object.fromEntries(Object.entries(colors).sort(([a], [b]) => a.localeCompare(b))),
    glyphs: facts.glyphs,
    controls,
  };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const text = `${JSON.stringify(table(JSON.parse(readFileSync(MEASURED, "utf8"))), null, 2)}\n`;
  if (process.argv.includes("--write")) {
    writeFileSync(OUTPUT, text);
    console.log("wrote rules/controls/appkit.v1.json");
  } else {
    const same = readFileSync(OUTPUT, "utf8") === text;
    console.log(same ? "appkit look: same as generated" : "appkit look: differs from the measured file");
    process.exitCode = same ? 0 : 1;
  }
}
