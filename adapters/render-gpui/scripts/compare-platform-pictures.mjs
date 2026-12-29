#!/usr/bin/env node
// Compares the pictures dui paints of platform controls with the pictures that the platform's
// own toolkit draws of the same controls in a reference host. Build the tools and run the host
// first:
//   cargo build --example expand_controls -p dui-core
//   cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml \
//     --target-dir adapters/render-gpui/target
//   node scripts/platforms/appkit-controls.mjs (or uikit-, flutter-, compose-, gtk- or android-controls.mjs)
//   node adapters/render-gpui/scripts/compare-platform-pictures.mjs [--host appkit|appkit-values|appkit-values-truncation|appkit-values-stripes|swiftui-stripes|swiftui-corners|uikit|uikit-phone|uikit-values|iphone-values|ios-panels|ipad-panels|flutter|compose|gtk|gtk-default|android|android-material|android-material2|android-layouts|flutter-styles|flutter-text-mask|compose-styles|gtk-styles]
//     [--filter a,b] [--look NAME] [--color N] [--pixels N] [--near N] [--scale N] [--json FILE] [--out DIR]
//     [--proofs [FILE]] [--seed #RRGGBB]
// For --host flutter-layers, use the pinned Flutter captures and --check-ledger.
// It always writes a separate proof, and never updates either renderer column.
// For control hosts, --proofs records in fixtures/platform-verdicts.json (or FILE) what the host's pictures prove
// of the render cells whose value Chrome cannot draw (platform-proofs.mjs): each equal picture
// that declares such a value is drawn again without it, and proves the cell when that changes
// dui's picture. It needs a whole run in the host's own look.
// --look draws the cases in another look than the host's, to see where two looks agree.
// The metric is the one used by the gpui-pictures Rust example: a pixel differs when its color is more
// than N (24) outside the range of the pixels next to it in the other picture. Pixels inside
// the rect where the toolkit puts the title count apart, as text: the two sides rasterize
// glyphs with their own antialiasing. What no rasterizer makes counts all the same
// (picture-extents.mjs): a box behind the text that ends elsewhere or has another color, and a
// text whose ink is over a point wider or narrower. A case is equal with at most --pixels (8) other pixels,
// near with at most --near percent (2) of the control's area, and different otherwise. More rules
// make that worse (picture-rules.mts). A square of 4 x 4 points outside the texts whose every pixel
// differs, a text with another number of lines, and one that is not found near its place are
// different. Such a square whose color is more than 9 steps of 255 off to one side is a faint fill,
// and its picture at most near. A picture whose look does not describe the variant is limited,
// because it is right by chance. A case
// whose host picture has a capture limit is reported as limited, with the reason. One whose
// texts are in San Francisco needs a Mac (picture-machines.mjs). A case with
// a `gap` shows a known difference: it counts as what it is, is listed with its reason, and
// fails the run once it is equal, because the list is then out of date.
// A text must be there on both sides (picture-texts.mjs): a picture without one of its texts,
// or with a text the model has no place for, is `textMissing`, and one whose text shows in
// another color is `textColor`, whatever the pixels around it say. Two rasterizers may put the
// same ink on more or fewer pixels; that is no other color. One that shows another word at a
// place than the host is `textWrong`: by the host's own text (picture-words.mjs), or by the
// shapes of the glyphs where the host says none and both sides draw the same faces.
// The shift of each text that stands elsewhere than in the host's picture is reported too
// (picture-shifts.mjs), as a number of its own that changes no verdict.
// The color limit hides an edge fainter than it, such as a field's border. So every color
// the host measured at a point and that differs from the window by less than the limit is
// checked apart: our picture must have it at that point within 3. A point where the host's
// own picture does not show the measured color is not checked.
// The pictures have one pixel for a point, except those of Android: it rounds the sizes of its
// views to whole pixels, and no device of today has one pixel for a dp, so it is compared at 2x.
// --scale compares at another scale the host drew: Catalyst shrinks its glass from two pixels.

import fs from "node:fs";
import path from "node:path";
import { adapterRoot, drawInDui, option, repoRoot, run } from "./chrome-models.mjs";
import { contentNodes, declare, givenStyle, location, px, sizeName, textNode } from "./picture-content.mjs";
import { needsMac, reportTotal } from "./picture-machines.mjs";
import { extentsIn, reportWider } from "./picture-extents.mjs";
import { exactMarks, gapsGone, marks, reportGaps, reportSkipped, windowEnd } from "./picture-diff.mjs";
import { androidEnvironment, androidTree, factEnvironment, factSelection, factTree } from "./style-cases.mjs";
import { compareHeights } from "./picture-heights.mts";
import { casesLeftOut, reportLeftOut } from "./picture-left-out.mts";
import { reportStrict, strictVerdict } from "./picture-rules.mts";
import { isAnotherText, lostTexts, movedTexts, reportMoved } from "./picture-shifts.mjs";
import { faintFill, solidDifference } from "./picture-solids.mts";
import { compareWords, waysToWrite } from "./picture-words.mjs";
import { compareTexts, textFrames, textPlaces } from "./picture-texts.mjs";
import { colorAt, spread } from "./pixels.mts";
import { readPng } from "./png.mjs";
import { cellUses, hostFindings, isProof, proofsPath, rewrittenModel, sameValueTries, triedPictures, valueWords, withoutCell, writeHostProofs } from "./platform-proofs.mjs";
import { tintAt } from "../../../adapters/native-map/app-tint.mts";
import { seedColors, withThemeColors } from "../../../adapters/native-map/theme-colors.mts";
import { valueCases, valueModel } from "./value-models.mjs";
import { controlOf, lookTables } from "../../native-map/proof-host.mts";
import { limitOfMac, limitOfPhone, reasonOfMac, shapedByPhone, uikitTableOfMac } from "../../../target/look-tools/look-facts.cjs";
import { fonts as composeFonts } from "../../../scripts/platforms/compose-controls.mjs";

/// The kinds that nothing of Mac Catalyst says how they look.
const SHAPED_BY_PHONE = shapedByPhone();
/// The kinds of SwiftUI that take no content.
const HOLDS_NOTHING = ["divider"];
/// A hosted SwiftUI case without `slots` holds plain blocks and symbols, to measure where the parts
/// go; a model holds no such content.
const hasKnownContent = (one) => Boolean(one.slots) || HOLDS_NOTHING.includes(one.kind) || !one.source.startsWith("SwiftUI.");

// Both hosts record their table's actual row frames on macOS.
const stripes = (name) => ({
  measured: `target/${name}/measured.v1.json`,
  pictures: `target/${name}/pictures`,
  margin: 8,
  windowColor: "window",
  values: "appkit",
  compared: () => true,
});

const HOSTS = {
  "appkit-values-stripes": stripes("appkit-values-stripes"),
  "swiftui-stripes": stripes("swiftui-stripes"),
  // SwiftUI ImageRenderer and the same SDK calls as facts, from scripts/platforms/swiftui-corners.swift.
  "swiftui-corners": {
    measured: "target/swiftui-corners/measured.v1.json",
    pictures: "target/swiftui-corners/pictures",
    margin: 20,
    windowColor: "window",
    tree: factTree("macOS"),
    compared: () => true,
  },
  appkit: {
    platform: "macos",
    // The app of a seeded run has the color in its bundle.
    seeds: () => "NSAccentColorName",
    measured: "rules/controls/measured/appkit.v1.json",
    pictures: "target/appkit-host/pictures",
    margin: 8,
    windowColor: "windowBackgroundColor",
    // Both sides draw the faces of the system with Core Text.
    sameFaces: true,
    // AppKit lays its views out for the screen of the Mac, also for the pictures at 1x.
    screenScale: 2,
    compared: () => true,
  },
  uikit: {
    platform: "ios",
    // SwiftUI tints its views, UIKit its window.
    seeds: ({ source }) => (source.startsWith("SwiftUI.") ? "tint" : "tintColor"),
    sameFaces: true,
    measured: "rules/controls/measured/uikit.v1.json",
    pictures: "target/uikit-host/pictures",
    margin: 8,
    windowColor: "systemBackground",
    // Some kinds have another shape on an iPhone.
    compared: (one) => !SHAPED_BY_PHONE.includes(one.kind) && hasKnownContent(one),
    // A control with more than its own box, such as the list under a search bar, sizes itself.
    framesRoom: (one) => one.given?.inset !== undefined,
    limit: limitOfMac,
    // The table has the values of an iPhone.
    ownLook: () => uikitTableOfMac(),
  },
  // Small trees of UIKit's own objects that show one native value each, for the values that no
  // browser can show; see scripts/platforms/value-cases.mjs.
  "uikit-values": {
    measured: "rules/controls/measured/uikit-values.v1.json",
    pictures: "target/uikit-values/pictures",
    margin: 8,
    windowColor: "window",
    // Catalyst draws every layer with two pixels for a point and shrinks a picture at 1x.
    scale: 2,
    values: "uikit",
    compared: () => true,
    ownLook: () => uikitTableOfMac(),
  },
  // The same cases and the materials on a simulated iPhone.
  "iphone-values": {
    measured: "rules/controls/measured/iphone-values.v1.json",
    pictures: "target/iphone-values/pictures",
    margin: 8,
    windowColor: "window",
    scale: 2,
    values: "iphone",
    compared: () => true,
    // macOS thickens glyphs for its own screens; an iPhone does not.
    plainGlyphs: true,
  },
  // Ordered truncation settings on a macOS CATextLayer.
  "appkit-values-truncation": {
    measured: "target/appkit-values-truncation/measured.v1.json",
    pictures: "target/appkit-values-truncation/pictures",
    margin: 0,
    windowColor: "window",
    values: "appkit",
    compared: () => true,
  },
  // The same for the values that only AppKit has.
  "appkit-values": {
    measured: "rules/controls/measured/appkit-values.v1.json",
    pictures: "target/appkit-values/pictures",
    margin: 8,
    windowColor: "window",
    scale: 2,
    values: "appkit",
    compared: () => true,
  },
  // The panels that iOS lays out itself, cut from pictures of a simulated iPhone; see
  // scripts/platforms/ios-panels.mjs. A panel reaches to the sides of the screen.
  "ios-panels": {
    measured: "rules/controls/measured/ios-panels.v1.json",
    scale: 3,
    pictures: "target/ios-panels/pictures",
    margin: 0,
    // A bubble has a size of its own beside its arrow.
    framesRoom: (one) => one.given?.width !== undefined,
    look: () => "uikit",
    compared: () => true,
  },
  // The same of an iPad, whose window is wide enough for columns.
  "ipad-panels": {
    measured: "rules/controls/measured/ipad-panels.v1.json",
    scale: 2,
    pictures: "target/ipad-panels/pictures",
    margin: 0,
    look: () => "uikit",
    compared: () => true,
  },
  // One host draws two looks: each case names its own, and stands on that look's window.
  flutter: {
    measured: "rules/controls/measured/flutter.v1.json",
    pictures: "target/flutter-host/pictures",
    margin: 8,
    windowColor: (one) => (one.look === "cupertino" ? "systemBackground" : "surface"),
    // Flutter's material widgets draw in the flutter look, which extends material3.
    look: (one) => (one.look === "material3" ? "flutter" : one.look),
    inSanFrancisco: (one) => one.look === "cupertino",
    compared: () => true,
    // A material widget sizes itself in the loose constraints of a column, and its frame
    // holds the minimum interactive size around it: the frame is the room it stands in, not
    // its size. Cupertino text draws in the test's placeholder font, whose widths no look
    // knows, so a Cupertino widget takes the frame the host measured. The overlay of a picker has no
    // text, and keeps a margin of its own in that frame.
    framesRoom: (one) => one.look === "material3" || one.kind === "picker-overlay",
    // The engine behind `flutter test` has a view of 3 device pixels per dp, whatever ratio the
    // test asks for, and `Canvas.drawShadow` takes the light in device pixels. So a shadow in
    // a 1x picture is that of a box three times as high.
    raised: 3,
    // The Roboto faces of the Flutter SDK that the host test loads.
    fonts: () => {
      if (!process.env.DUI_FLUTTER) throw new Error("DUI_FLUTTER must name the flutter command of an installed SDK, whose fonts the host drew with");
      return path.join(path.dirname(process.env.DUI_FLUTTER), "cache/artifacts/material_fonts");
    },
  },
  // Desktop Compose draws Material 3 with Skia on the JVM; see scripts/platforms/compose-host.
  compose: {
    sameFaces: true,
    // Whose converter reads a case that names a composable with what the app gave it.
    toolkit: "Compose",
    measured: "rules/controls/measured/compose.v1.json",
    pictures: "target/compose-host/pictures",
    margin: 8,
    windowColor: "surface",
    look: (one) => one.look,
    compared: () => true,
    // The screen each picture is cut from (Host.kt). Its light stands above the middle of the
    // screen's top edge, so our picture is drawn in a window of the same size.
    screen: (one) => one.screen ?? { width: 640, height: 320 },
    // Each composable sizes itself, and its frame holds the 48dp minimum interactive size.
    framesRoom: () => true,
    // The Roboto faces the host loaded.
    fonts: () => composeFonts(),
  },
  // GTK 4 with libadwaita, drawn by scripts/platforms/gtk-host on Linux; its output folder is
  // copied here with the fonts it drew with.
  gtk: {
    measured: "rules/controls/measured/gtk.v1.json",
    pictures: "target/gtk-host/pictures",
    margin: 8,
    windowColor: "window",
    look: () => "adwaita",
    compared: () => true,
    fonts: () => path.join(repoRoot, "target/gtk-host/fonts"),
    // macOS thickens glyphs for its own screens; this system does not.
    plainGlyphs: true,
  },
  // The same host with GTK's own theme (DUI_GTK_THEME=gtk).
  "gtk-default": {
    measured: "rules/controls/measured/gtk-default.v1.json",
    pictures: "target/gtk-default-host/pictures",
    margin: 8,
    windowColor: "window",
    look: () => "gtk",
    compared: () => true,
    fonts: () => path.join(repoRoot, "target/gtk-default-host/fonts"),
    // macOS thickens glyphs for its own screens; this system does not.
    plainGlyphs: true,
  },
  // Android's own views, drawn by layoutlib in the device's own theme; see
  // scripts/platforms/android-host.
  android: {
    measured: "rules/controls/measured/android.v1.json",
    scale: 2,
    pictures: "target/android-host/pictures",
    margin: 8,
    windowColor: "window",
    look: () => "android-views",
    compared: () => true,
    // The light of a shadow stands above the middle of the screen's top edge.
    screen: () => measured.system.screen,
    // Each view sizes itself in the room its frame gives.
    framesRoom: () => true,
    fonts: () => path.join(repoRoot, "target/android-host/fonts"),
    // macOS thickens glyphs for its own screens; this system does not.
    plainGlyphs: true,
  },
};
// Material Components for Android, drawn by the same host (android-controls.mjs --material).
HOSTS["android-material"] = {
  ...HOSTS.android,
  measured: "rules/controls/measured/android-material.v1.json",
  pictures: "target/android-host/material/drawn/pictures",
  look: () => "android-material",
};
// The same library in its design before Material 3 (android-controls.mjs --material --older).
HOSTS["android-material2"] = {
  ...HOSTS["android-material"],
  measured: "rules/controls/measured/android-material2.v1.json",
  pictures: "target/android-host/material/older/pictures",
  look: () => "android-material2",
};
// The layouts of the same host's small application (android-controls.mjs --layouts), each with a
// style value of its own; the model is what the converter makes of the layout.
HOSTS["android-layouts"] = {
  ...HOSTS.android,
  measured: "rules/controls/measured/android-layouts.v1.json",
  pictures: "target/android-host/layouts/pictures",
  tree: (one, scheme) => androidTree(one, scheme, measured.system, scale),
  environment: androidEnvironment,
};
// The cases of the Flutter host that set style values (flutter-controls.mjs --styles).
HOSTS["flutter-styles"] = {
  ...HOSTS.flutter,
  measured: "rules/controls/measured/flutter-styles.v1.json",
  pictures: "target/flutter-host/styles/pictures",
  tree: factTree("Flutter"),
  environment: factEnvironment,
  selection: factSelection,
};
// Unfocused EditableText with explicit custom masks and a plain control.
HOSTS["flutter-text-mask"] = {
  ...HOSTS["flutter-styles"],
  measured: "target/flutter-text-mask/measured.v1.json",
  pictures: "target/flutter-text-mask/pictures",
};
// The composables of the Android host that set style values (android-controls.mjs --compose).
HOSTS["compose-styles"] = {
  ...HOSTS.android,
  measured: "rules/controls/measured/compose-styles.v1.json",
  pictures: "target/android-host/compose/drawn/pictures",
  tree: factTree("Compose"),
  fonts: () => path.join(repoRoot, "target/android-host/compose/drawn/fonts"),
};
// The cases of the GTK host that set style values (DUI_GTK_RUN=styles).
HOSTS["gtk-styles"] = {
  ...HOSTS.gtk,
  measured: "rules/controls/measured/gtk-styles.v1.json",
  pictures: "target/gtk-host/styles/pictures",
  tree: factTree("GTK"),
  environment: factEnvironment,
  fonts: () => path.join(repoRoot, "target/gtk-host/styles/fonts"),
};
// The cases of the UIKit host that the runtime of an iPhone draws (uikit-phone.mjs).
HOSTS["uikit-phone"] = {
  ...HOSTS.uikit,
  measured: "rules/controls/measured/uikit-phone.v1.json",
  pictures: "target/uikit-phone/pictures",
  look: () => "uikit",
  scale: 3,
  compared: (one) => hasKnownContent(one) && !reasonOfMac(one),
  ownLook: undefined,
  limit: limitOfPhone,
  // macOS thickens glyphs for its own screens; an iPhone does not.
  plainGlyphs: true,
};
const SCENES = ["light", "dark", "light-inactive", "dark-inactive"];
/// Where each recorded text of the host goes in the control, by kind.
const SLOTS = {
  title: { "group-box": "title", "keyboard-shortcuts-row": "title", "about-dialog": "title", default: "label" },
  subtitle: { default: "subtitle" },
  string: { "text-label": "content", default: "text" },
  placeholder: { default: "placeholder" },
  content: { default: "content" },
  heading: { default: "title" },
  detail: { default: "text" },
  month: { default: "month" },
  year: { default: "year" },
  value: { default: "value" },
  // Names that the hosts and the looks share: the words of a button for a permission, and what
  // the dialog about an app says.
  ...Object.fromEntries(["lock", "unlock", "version", "website", "legal", "license", "document"].map((name) => [name, { default: name }])),
};

/// Texts the host records as items, each one a control of its own in the content, selected
/// when it is the item the host's `index` names.
const ITEMS = { segments: "segment" };

const look = option("--host", "appkit");
if (look === "appkit-replicators") {
  const { runReplicators } = await import("./replicators.mts");
  runReplicators();
  process.exit(0);
}
if (look === "flutter-layers") {
  const { runMetrics } = await import("./metric-lengths.mts");
  await runMetrics();
  process.exit(process.exitCode ?? 0);
}
// `--seed #2e7d32` compares the cases that the host drew in an app of that color (`--seed` of the
// host's own script): the colors that Material makes from it, or the tint of an Apple app.
const seed = option("--seed");
if (look === "compose-styles" && process.argv.includes("--metric-lengths")) {
  const { runCompose } = await import("./metric-lengths/compose.mjs");
  runCompose();
  process.exit(0);
}
if (process.argv.includes("--metric-lengths")) {
  const { runMetrics } = await import("./metric-lengths.mts");
  await runMetrics();
  process.exit(0);
}
const host = { ...HOSTS[look], ...(seed ? { measured: `target/${look}-host-seeded/measured.v1.json`, pictures: `target/${look}-host-seeded/pictures` } : {}) };
/// A Cupertino app has the color itself as its primary color.
const material = () => ({ colors: seedColors(look, seed), beside: { look: "cupertino", colors: { tint: { light: seed, dark: seed } } } });
/// What the app of a case says about its color.
const seedsOf = (one) => (host.seeds ? tintAt(host.platform, { arguments: { [host.seeds(one)]: seed } }) : material());
/// The colors of the app around the control of a case: of the whole app, and of a view in it.
const appTheme = (one) => (one.given?.said ? tintAt(host.platform, { arguments: one.given.said }, seed ? seedsOf(one) : undefined) : seed ? seedsOf(one) : undefined);
/// Gives every control of a tree the colors of the app's theme.
function dressed(node, theme) {
  if (node.control) node.control = withThemeColors(node.control, theme);
  (node.children ?? []).forEach((child) => dressed(child, theme));
  return node;
}
const otherLook = option("--look");
/// The look a case is drawn in, and the measured color of the window it stands on.
const lookOf = (one) => otherLook ?? host.look?.(one) ?? look;
/// The window around the control: none when the control covers the screen.
const marginOf = (one) => one.margin ?? host.margin;
const windowOf = (one, dark) => {
  // What stands behind a control the host opened over the screen, such as a scrim.
  const behind = one.scenes[dark ? "dark" : "light"]?.window;
  if (behind) return behind;
  const name = typeof host.windowColor === "function" ? host.windowColor(one) : host.windowColor;
  return measured.colors[name][dark ? "dark" : "light"];
};
/// The content color of the window, where the host has one: what stands in it without a color
/// of its own takes it.
const contentOf = (dark) => {
  const content = measured.colors?.onSurface?.[dark ? "dark" : "light"];
  return content ? [declare("color", { kind: "color", value: content })] : [];
};
const out = path.resolve(option("--out", path.join(adapterRoot, "target/platform-pictures", look)));
const read = (file) => JSON.parse(fs.readFileSync(path.join(repoRoot, file), "utf8"));
/// How many pixels of the compared pictures one point has.
const scale = Number(option("--scale", host.scale ?? 1));
const measured = host.values ? valueCases(host.values, read(host.measured)) : read(host.measured);
if (host.limit) for (const [id, one] of Object.entries(measured.cases)) one.captureLimit ??= host.limit(id, one);
const tables = lookTables();
const drawn = (one) => Boolean(one.tree || host.tree || host.values || controlOf(tables, lookOf(one), one.kind));
const bareModelOf = host.values ? valueModel(host.values, host.margin, windowOf) : model;
/// The model of a case, its controls in the colors of the app and the system around them.
function modelOf(id, one, ...rest) {
  const made = bareModelOf(id, one, ...rest);
  for (const component of made.components) dressed(component.root, appTheme(one));
  return made;
}

/// The control of a case, in the frame of the host's layout.
function controlNode(one, scene) {
  const dark = scene.startsWith("dark");
  const state = [...one.states, ...(scene.endsWith("inactive") ? ["inactive"] : [])];
  const control = { kind: one.kind, look: lookOf(one), scheme: dark ? "dark" : "light" };
  if (one.variant) control.variant = one.variant;
  if (one.size) control.size = sizeName(one.size);
  if (state.length) control.state = state;
  if (one.numbers) control.numbers = one.numbers;
  const children = [];
  const slots = {};
  for (const [name, value] of Object.entries(one.texts ?? {})) {
    if (ITEMS[name]) {
      children.push(...value.map((text, at) => item(ITEMS[name], text, at, one.numbers ?? {}, { ...control, state })));
      continue;
    }
    const slot = SLOTS[name]?.[one.kind] ?? SLOTS[name]?.default;
    if (!slot) continue;
    for (const text of [value].flat()) {
      const child = `${slot}.${children.length}`;
      children.push(textNode(text, child));
      if (slot !== "content") (slots[slot] ??= []).push(child);
    }
  }
  if (Object.keys(slots).length) control.slots = slots;
  // The content of the case, and what a staged case was given by slot.
  children.push(...contentNodes(one, "piece", control, measured.colors?.onSurface), ...contentNodes({ slots: one.given?.slots }, "given", control, measured.colors?.onSurface));
  // Content the host's own layout placed inside the control, such as the label of a table
  // row, stands where the host put it: the app's layout, not the look.
  const placed = one.parts?.contentFrame;
  if (placed) {
    const content = children.filter((child) => child.id.startsWith("content."));
    const holder = {
      kind: "element",
      id: "content.placed",
      tag: "div",
      location,
      style: [declare("marginStart", px(placed.x))],
      children: content,
    };
    children.splice(0, children.length, ...children.filter((child) => !content.includes(child)), holder);
  }
  const element = { kind: "element", id: "control", tag: "Control", location, control };
  // The control takes the frame the host's layout gave it, as a container would: AppKit rounds
  // a fitting size up to whole points, so a 64.5pt button is 65pt wide, and that rounding is
  // the window's layout, not the look.
  if (!host.framesRoom?.(one)) element.style = sizedAs(one.geometry.frame);
  // A size the app gave the control, as a container gives one, stays the app's layout.
  else if (one.given) element.style = givenStyle(one.given);
  // The color the application chose in the control, and the one it put behind it.
  for (const property of ["accentColor", "background", "color"]) if (one.given?.[property]) element.style = [...(element.style ?? []), declare(property, { kind: "color", value: one.given[property] })];
  // The font of the system in a size of the app's own.
  if (one.given?.fontSize) element.style = [...(element.style ?? []), declare("fontFamily", { kind: "keyword", value: "system-ui" }), declare("fontSize", px(one.given.fontSize))];
  if (one.given?.lineHeight) element.style.push(declare("lineHeight", px(one.given.lineHeight)));
  // What the app's own arguments of the control say as style.
  const own = Object.entries(one.style ?? {}).map(([property, value]) => declare(property, { kind: "keyword", value }));
  // The color a chooser holds is the app's own accent color of it.
  if (one.texts?.color) own.push(declare("accentColor", { kind: "color", value: one.texts.color }));
  if (own.length) element.style = [...(element.style ?? []), ...own];
  if (children.length) element.children = children;
  return element;
}

/// The letters that a field of the host has selected, as its case counts them.
function selectedLetters({ numbers = {} }, { control }) {
  if (!numbers.selecting) return undefined;
  const [node] = control.slots.text;
  return { start: { node, offset: numbers["selection-start"] }, end: { node, offset: numbers["selection-end"] } };
}

const sizedAs = ({ width, height }) => [declare("width", px(width)), declare("height", px(height))];

/// A model of one case in one scene: the window background with the control at the margin.
function model(id, one, scene, width, height) {
  const dark = scene.startsWith("dark");
  const element = (host.tree ?? (one.tree && factTree(host.toolkit)))?.(one, dark ? "dark" : "light") ?? controlNode(one, scene);
  const inset = px(one.given?.inset ?? 0);
  const room = host.framesRoom?.(one)
    ? {
        kind: "element",
        id: "room",
        tag: "div",
        location,
        style: [...sizedAs(one.geometry.frame), declare("boxSizing", { kind: "keyword", value: "border-box" }), declare("paddingStart", inset), declare("paddingEnd", inset), declare("direction", { kind: "keyword", value: "column" }), declare("alignItems", { kind: "keyword", value: "start" })],
        children: [element],
      }
    : element;
  const background = windowOf(one, dark);
  const root = {
    kind: "element",
    id: "root",
    tag: "div",
    location,
    style: [
      declare("boxSizing", { kind: "keyword", value: "border-box" }),
      declare("width", px(width)),
      declare("height", px(height)),
      declare("background", { kind: "color", value: background }),
      ...contentOf(dark),
      declare("direction", { kind: "keyword", value: "column" }),
      declare("alignItems", { kind: "keyword", value: "start" }),
      ...["paddingEnd", "paddingBottom", "paddingStart"].map((side) => declare(side, px(marginOf(one)))),
      // `lower`: the part of a pixel by which the control starts below the picture's own first row.
      declare("paddingTop", px(marginOf(one) + (one.lower ?? 0))),
    ],
    children: [room],
  };
  const environment = host.environment?.(one);
  const textSelection = host.selection?.(one) ?? selectedLetters(one, element);
  return {
    schemaVersion: 1,
    ...(environment ? { environment } : {}),
    ...(textSelection ? { textSelection } : {}),
    extractor: { name: "compare-platform-pictures", version: "1" },
    files: [{ path: "host", language: "swift", sha256: "0".repeat(64) }],
    components: [{ id: `host#${id}`, name: id, location, root }],
    documentStyle: { rootFontSize: { value: 13, unit: "px" }, colorScheme: dark ? "dark" : "light" },
  };
}

/// One item of a control: a control of `kind` whose label is `text`, in the scheme, look and
/// state of its parent. The parent's numbers name the item that is selected (`index`), pointed
/// at (`hovered`) or asks for attention (`attention`).
function item(kind, text, at, numbers, parent) {
  const id = `${kind}.${text}`;
  const own = [["selected", "index"], ["hovered", "hovered"]].filter(([, name]) => numbers[name] === at).map(([state]) => state);
  const state = [...parent.state.filter((one) => one !== "selected"), ...own];
  const control = { kind, look: parent.look, scheme: parent.scheme, slots: { label: [`${id}/label`] } };
  if (state.length) control.state = state;
  if (numbers.attention === at) control.numbers = { attention: 1 };
  const label = { kind: "text", id: `${id}/label`, location, parts: [{ kind: "literal", value: text }] };
  return { kind: "element", id, tag: "Control", location, control, children: [label] };
}

/// The rects where the toolkit draws the title or the labels, one pixel wider on each side. One
/// that is tight around the ink of a text leaves out its faintest pixels, so it gets a point.
function textRects(one) {
  if (!one.texts && !one.content && !one.slots && !one.given) return [];
  return textFrames(one, marginOf(one), scale).map((frame) => {
    const more = frame.tight ? scale : 1;
    const [left, top] = [Math.floor(frame.x) - more, Math.floor(frame.y) - more];
    return { frame, left, top, right: Math.ceil(left + frame.width) + 2 * more, bottom: Math.ceil(top + frame.height) + 2 * more };
  });
}

const rgb = (hex) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));
/// The faint colors of one case and scene that our picture lacks, of those checked.
function faintEdges(job, dui, platform, limit) {
  const measuredHere = job.case.scenes[job.scene]?.measured ?? {};
  const window = rgb(windowOf(job.case, job.scene.startsWith("dark")));
  const found = { checked: 0, missing: [] };
  for (const [name, point] of Object.entries(job.case.points ?? {})) {
    const value = measuredHere[name];
    if (typeof value !== "string" || value.length !== 7 || spread(rgb(value), window) >= limit) continue;
    const [x, y] = [point.x, point.y].map((value) => Math.floor((marginOf(job.case) + value) * scale));
    if (spread(colorAt(platform, x, y), rgb(value)) > 3) continue;
    found.checked += 1;
    if (spread(colorAt(dui, x, y), rgb(value)) > 3) found.missing.push(name);
  }
  return found;
}

/// The part of a picture the host's picture shows: its top left corner.
function cropped(picture, { width, height }) {
  if (picture.width === width && picture.height === height) return picture;
  const row = width * picture.channels;
  const pixels = Buffer.alloc(row * height);
  for (let y = 0; y < height; y += 1) {
    const start = y * picture.width * picture.channels;
    Buffer.from(picture.pixels.buffer, picture.pixels.byteOffset + start, row).copy(pixels, y * row);
  }
  return { ...picture, width, height, pixels };
}

/// Multiplies every elevation of an expanded model by `factor`.
function raise(node, factor) {
  for (const one of node.style ?? []) if (one.property === "elevation") one.value.value *= factor;
  for (const child of node.children ?? []) raise(child, factor);
}

/// The icon font among the fonts of a host, as a file next to the models that draw with it. A
/// symbol of an application names the family only, and no system has that font installed.
const ICON_FONT = { family: "MaterialIcons", file: "MaterialIcons-Regular.otf", asset: "asset-material-icons.otf" };

function withIconFont(node) {
  const glyph = node.symbol?.glyph;
  if (glyph?.families.includes(ICON_FONT.family)) glyph.asset ??= ICON_FONT.asset;
  for (const child of node.children ?? []) withIconFont(child);
}

const rootOf = (job) => JSON.parse(fs.readFileSync(job.expanded, "utf8")).components[0].root;

/// What the comparison of one case says. A text that is missing or has another color decides
/// before the pixels around it do.
function verdictOf(job, { pixels, texts, words, ...found }, { most, near }) {
  const { width, height } = job.case.geometry.frame;
  if (needsMac(host, job.case)) return "needsMac";
  if (job.case.captureLimit) return "limited";
  if (pixels < 0) return "error";
  if (texts.missing.length) return "textMissing";
  if (words.wrong.length) return "textWrong";
  if (texts.recolored.length) return "textColor";
  const few = pixels <= near * width * height * scale ** 2 ? "near" : "different";
  return strictVerdict(pixels <= most ? "equal" : few, found);
}

/// A case that is there for the pixels an edge covers is compared pixel for pixel.
// A case may ask for a smaller difference of color than the run, for something faint.
const marksOf = (one) => (a, b) => (one.exact ? exactMarks : marks)(a, b, one.limit ?? limit);

/// A line of text of the render report, in the pixels of the picture.
const inPixels = (line) => ({ ...line, x: line.x * scale, y: line.y * scale, width: line.width * scale, height: line.height * scale });

/// The texts of a case at whose places dui shows another word than the host. The words that the
/// host records decide, and the shapes of the glyphs where it records none.
function otherWords(job, places, painted, [dui, platform]) {
  const said = (some) => compareWords(some, painted, waysToWrite(rootOf(job)));
  const { wrong, unread } = said(places.filter(({ isSaid }) => isSaid));
  // The other places have the texts of the app in their order, which the shapes confirm.
  const guessed = places.filter(({ isSaid }) => !isSaid);
  const strange = said(guessed);
  const isGiven = ({ frame }) => ![...unread, ...strange.unread, ...strange.wrong].some((one) => one.frame === frame);
  const others = host.sameFaces ? [...guessed, ...unread] : [];
  const byShape = others.filter((place) => isAnotherText(dui, platform, place.frame, scale, isGiven(place))).map(({ text, frame }) => ({ text, frame }));
  return { wrong: [...wrong, ...byShape], unread };
}

function compare(job, limit) {
  const report = JSON.parse(fs.readFileSync(`${job.dui}.json`, "utf8"));
  if (report.error) return { pixels: -1, text: 0, error: report.error };
  const dui = cropped(readPng(job.dui), job);
  const platform = readPng(job.host);
  const mark = marksOf(job.case)(dui, platform);
  // The pixels of a text do not count, but for those that no rasterizer makes.
  const rects = textRects(job.case).map((rect) => ({ ...rect, ...extentsIn([dui, platform], rect.frame, scale) }));
  const excused = rects.filter(({ wider }) => !wider);
  const boxes = new Set(rects.flatMap(({ box }) => box));
  for (const at of boxes) mark[at] = 1;
  const isText = (x, y) => !boxes.has(y * dui.width + x) && excused.some((rect) => x >= rect.left && x < rect.right && y >= rect.top && y < rect.bottom);
  const pastWindow = windowEnd(platform, job.case.geometry.frame, scale);
  let [pixels, text, skipped] = [0, 0, 0];
  mark.forEach((set, at) => {
    if (!set) return;
    const [x, y] = [at % dui.width, Math.floor(at / dui.width)];
    if (pastWindow(x, y)) {
      skipped += 1;
      return;
    }
    if (isText(x, y)) text += 1;
    else pixels += 1;
  });
  const faint = faintEdges(job, dui, platform, limit);
  const texts = compareTexts(job.case, rootOf(job), [dui, platform], { margin: marginOf(job.case), scale, limit });
  const places = textPlaces(job.case, marginOf(job.case), scale);
  const painted = report.texts.map(inPixels);
  const words = otherWords(job, places, painted, [dui, platform]);
  const heights = compareHeights(places, painted, [dui, platform]);
  const isLeftOut = (x, y) => pastWindow(x, y) || isText(x, y);
  const [solid, fill] = [solidDifference(mark, dui.width, scale, isLeftOut), faintFill(dui, platform, scale, isLeftOut)];
  const lost = lostTexts(places, [dui, platform], scale);
  const moved = movedTexts(places, [dui, platform], scale);
  // The places begin with the frames of the rects.
  const resized = rects.flatMap(({ wider }, at) => (wider ? [{ text: places[at].text, wider }] : []));
  return { pixels, text, skipped, texts, words, heights, solid, lost, faintFill: fill, moved, resized, faint, unrenderable: (report.unrenderable ?? []).map((issue) => issue.property) };
}

const filters = option("--filter")?.split(",").filter(Boolean);
const pictureOf = (id, scene) => path.join(repoRoot, host.pictures, `${id}-${scene}@${scale}x.png`);
const chosen = Object.entries(measured.cases).filter(([id]) => !filters || filters.some((part) => id.includes(part)));
const scenesOf = (id) => SCENES.filter((scene) => fs.existsSync(pictureOf(id, scene)));
const leftOut = casesLeftOut(chosen, { isDrawn: drawn, isCompared: host.compared, scenesOf });
const jobs = [];
fs.rmSync(out, { recursive: true, force: true });
for (const dir of ["models", "expanded", "dui"]) fs.mkdirSync(path.join(out, dir), { recursive: true });
for (const [id, one] of chosen) {
  if (!drawn(one) || !host.compared(one)) continue;
  for (const scene of scenesOf(id)) {
    const picture = pictureOf(id, scene);
    const { width, height } = readPng(picture);
    const name = `${id}-${scene}`;
    const file = path.join(out, "models", `${name}.json`);
    fs.writeFileSync(file, JSON.stringify(modelOf(id, one, scene, Math.ceil(width / scale), Math.ceil(height / scale))));
    jobs.push({ id, scene, case: one, name, width, height, model: file, host: picture,
      expanded: path.join(out, "expanded", `${name}.json`), dui: path.join(out, "dui", `${name}.png`) });
  }
}
// `--at` holds for the files after it.
jobs.sort((a, b) => (a.case.moment ?? -1) - (b.case.moment ?? -1));
if (!jobs.length) throw new Error(`no pictures of the ${look} host; run its script first`);
// The faces the host's own pictures draw with, when it names them (DUI_DRAW_FONTS).
const fonts = host.fonts?.();
if (fonts) process.env.DUI_DRAW_FONTS = fonts;
// The tables as they are on disk, so that a changed look needs no build.
/// The tables of the looks, with the one that a host has in place of its own.
function looksOf() {
  const shared = path.join(repoRoot, "rules/controls");
  if (!host.ownLook) return shared;
  const folder = path.join(out, "looks");
  fs.cpSync(shared, folder, { recursive: true, filter: (file) => file === shared || file.endsWith(".v1.json") });
  const own = host.ownLook();
  fs.writeFileSync(path.join(folder, `${own.look}.v1.json`), JSON.stringify(own));
  return folder;
}
const looks = ["--looks", looksOf()];
// A look has thousands of pictures, more than one command line can name.
const FILES_OF_ONE_RUN = 500;
/// Draws the controls of models into others: each entry is `{ case, model, expanded }`.
async function expandAll(entries) {
  await Promise.all(Array.from({ length: Math.ceil(entries.length / FILES_OF_ONE_RUN) }, (_, at) => {
    const share = entries.slice(at * FILES_OF_ONE_RUN, (at + 1) * FILES_OF_ONE_RUN);
    return run(path.join(repoRoot, "target/debug/examples/expand_controls"), looks.concat(share.flatMap((one) => [...(one.case.moment === undefined ? [] : ["--at", String(one.case.moment)]), one.model, one.expanded])));
  }));
  const iconFont = fonts && path.join(fonts, ICON_FONT.file);
  const hasIcons = iconFont && fs.existsSync(iconFont);
  if (!host.raised && !hasIcons) return;
  for (const { expanded: file } of entries) {
    const expanded = JSON.parse(fs.readFileSync(file, "utf8"));
    if (host.raised) raise(expanded.components[0].root, host.raised);
    if (hasIcons) {
      withIconFont(expanded.components[0].root);
      fs.copyFileSync(iconFont, path.join(path.dirname(file), ICON_FONT.asset));
    }
    fs.writeFileSync(file, JSON.stringify(expanded));
  }
}
await expandAll(jobs);
const list = path.join(out, "dui.tsv");
const screenOf = (job) => host.screen?.(job.case) ?? { width: Math.ceil(job.width / scale), height: Math.ceil(job.height / scale) };
fs.writeFileSync(list, jobs.map((job) => [job.expanded, job.dui, screenOf(job).width, screenOf(job).height, scale, host.screenScale ?? scale].join("\t")).join("\n"));
await drawInDui(list, { plainGlyphs: host.plainGlyphs });

const limit = Number(option("--color", "24"));
const most = Number(option("--pixels", "8"));
const near = Number(option("--near", "2")) / 100;
const rows = jobs.map((job) => {
  const shown = rootOf(job).children[0];
  const open = (shown.control ?? shown.children?.[0]?.control)?.open ?? [];
  const found = compare(job, limit);
  return { id: job.id, scene: job.scene, kind: job.case.kind, verdict: verdictOf(job, { ...found, open }, { most, near }), ...found, open, captureLimit: job.case.captureLimit, gap: job.case.gap };
});
const kinds = {};
for (const row of rows) {
  const entry = (kinds[row.kind] ??= { equal: 0, near: 0, different: 0, textMissing: 0, textWrong: 0, textColor: 0, limited: 0, needsMac: 0, error: 0, unchecked: 0, heights: 0, text: 0, faint: 0, faintMissing: 0 });
  entry[row.verdict] += 1;
  entry.text += row.text > 0 ? 1 : 0;
  entry.unchecked += row.texts?.unchecked ?? 0;
  entry.heights += row.heights?.unchecked.length ?? 0;
  entry.faint += row.faint?.checked ?? 0;
  entry.faintMissing += row.faint?.missing.length ?? 0;
}
for (const [kind, count] of Object.entries(kinds).sort(([a], [b]) => a.localeCompare(b))) {
  const more = [count.textMissing && `${count.textMissing} with a missing text`, count.textWrong && `${count.textWrong} with another text`, count.textColor && `${count.textColor} with a text in another color`, count.limited && `${count.limited} limited`, count.needsMac && `${count.needsMac} need a Mac`, count.error && `${count.error} errors`].filter(Boolean);
  const faint = count.faint ? `; faint edges ${count.faint - count.faintMissing}/${count.faint}` : "";
  const unchecked = count.unchecked ? `; ${count.unchecked} texts without a recorded place` : "";
  const heights = count.heights ? `; ${count.heights} texts whose height is not checked` : "";
  console.log(`${kind}: ${count.equal} equal, ${count.near} near, ${count.different} different${more.map((one) => `, ${one}`).join("")}; text differs in ${count.text}${faint}${unchecked}${heights}`);
}
for (const line of [...reportMoved(rows, look), ...reportWider(rows, look), ...reportStrict(rows, look)]) console.log(line);
for (const line of reportSkipped(rows)) console.log(line);
for (const line of reportGaps(rows)) console.log(line);
for (const line of reportLeftOut(leftOut, look)) console.log(line);
for (const line of reportTotal(rows)) console.log(line);
const json = option("--json");
if (json) fs.writeFileSync(json, JSON.stringify(rows, null, 1));
if (gapsGone(rows)) process.exitCode = 1;
if (process.argv.includes("--proofs")) await recordProofs(rows);

/// Draws models of host pictures again in `dir`, and gives the drawn pictures in their order.
/// Each entry is `{ picture, model, authored }`: the picture whose screen it is drawn on, the
/// model, and whether its controls are still to be drawn.
async function drawAgain(dir, entries) {
  fs.mkdirSync(dir, { recursive: true });
  const drawn = entries.map(({ picture, model, authored }, at) => {
    const file = path.join(dir, `${at}.json`);
    fs.writeFileSync(file, JSON.stringify(model));
    return { case: picture.job.case, picture, authored, model: file, expanded: file, png: path.join(dir, `${at}.png`) };
  });
  // In the order of the moments, because `--at` holds for the files after it.
  await expandAll(drawn.filter(({ authored }) => authored).sort((a, b) => (a.case.moment ?? -1) - (b.case.moment ?? -1)));
  const list = path.join(dir, "dui.tsv");
  fs.writeFileSync(list, drawn.map(({ picture, expanded, png }) => [expanded, png, screenOf(picture.job).width, screenOf(picture.job).height, scale, host.screenScale ?? scale].join("\t")).join("\n"));
  // Drawn as the host's pictures were, so that an unchanged model gives the same picture.
  if (drawn.length) await drawInDui(list, { plainGlyphs: host.plainGlyphs });
  return drawn.map(({ png }) => (JSON.parse(fs.readFileSync(`${png}.json`, "utf8")).error ? undefined : readPng(png)));
}

/// Draws each equal picture that declares a value Chrome cannot draw again without that value,
/// and records which cells the host's pictures prove. A cell of a proven property in another
/// unit, as clamp, as a token or inherited is proven when the proven picture, drawn with the
/// value written so, is the same picture.
async function recordProofs(rows) {
  if (filters || otherLook) throw new Error("proofs are recorded from a whole run in the host's own look");
  const given = option("--proofs");
  const file = given && !given.startsWith("--") ? path.resolve(given) : proofsPath;
  const wanted = new Set(read("rules/render/web.json").cells.filter((row) => row.reason === "no-official-renderer-proof" && row.cell.startsWith("style.")).map((row) => row.cell));
  const pictures = rows.map((row, at) => ({
    name: `${jobs[at].id} (${jobs[at].scene})`,
    case: jobs[at].id,
    job: jobs[at],
    equal: row.verdict === "equal",
    own: new Set(Object.entries(jobs[at].case.style ?? {}).map(([property, value]) => `style.${property}=${value}`)),
    uses: cellUses(rootOf(jobs[at])),
  }));
  const equal = pictures.filter((picture) => picture.equal);
  // A look may use a value of the application for its parts, so such a value is changed in the
  // model before the controls are drawn.
  const sourceOf = (picture, cell) => {
    const [model, expanded] = [picture.job.model, picture.job.expanded].map((file) => JSON.parse(fs.readFileSync(file, "utf8")));
    const authored = model.components.some((component) => cellUses(component.root).has(cell));
    return authored ? { model, authored } : { model: expanded, authored };
  };
  const without = [...triedPictures(equal, wanted)].flatMap(([cell, tried]) => tried.map((picture) => {
    const { model, authored } = sourceOf(picture, cell);
    for (const component of model.components) component.root = withoutCell(component.root, cell);
    return { cell, picture, model, authored };
  }));
  const drawnWithout = await drawAgain(path.join(out, "without"), without);
  const shown = new Map();
  without.forEach((draw, at) => {
    const entry = shown.get(draw.cell) ?? {};
    shown.set(draw.cell, entry);
    if (entry.shown || !drawnWithout[at]) return;
    const changed = marksOf(draw.picture.job.case)(drawnWithout[at], readPng(draw.picture.job.dui)).reduce((sum, set) => sum + set, 0) > most;
    if (changed) entry.shown = draw.picture.name;
    else entry.unseen ??= draw.picture.name;
  });
  const findings = hostFindings({ wanted, equal, unequal: pictures.filter((picture) => !picture.equal), shown });
  const proven = new Map([...shown].filter(([, entry]) => entry.shown).map(([cell, entry]) => [cell, pictures.find((picture) => picture.name === entry.shown)]));
  const tries = sameValueTries(proven, wanted).flatMap((one) => {
    const { model, authored } = sourceOf(one.picture, one.proven);
    const rewritten = rewrittenModel(model, one.proven, one.form, screenOf(one.picture.job));
    return rewritten ? [{ ...one, ...rewritten, authored }] : [];
  });
  const drawnSame = await drawAgain(path.join(out, "same"), tries);
  tries.forEach((one, at) => {
    if ((findings[one.cell] && isProof(findings[one.cell])) || !drawnSame[at]) return;
    if (drawnSame[at].pixels.equals(readPng(one.picture.job.dui).pixels))
      findings[one.cell] = `same picture as the proven ${one.picture.name} with ${valueWords(one.original)}`;
  });
  const options = ["--color", "--pixels", "--near", "--scale"].flatMap((name) => (option(name) === undefined ? [] : [name, option(name)]));
  // A run at another scale than the host's own is recorded apart: its pictures are others.
  const key = scale === (host.scale ?? 1) ? look : `${look}@${scale}x`;
  writeHostProofs(key, { host: look, source: measured.source, options }, findings, file);
  const count = Object.values(findings).filter(isProof).length;
  console.log(`${count} of ${wanted.size} cells that Chrome cannot draw are proven by the ${look} host; ${without.length + tries.length} pictures drawn again`);
}
