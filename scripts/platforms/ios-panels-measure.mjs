// Reads the pictures that ios-panels.mjs took of the panels of iOS: cuts each panel out of the
// screen and records the colors, the marks and the texts it has at the places named here. The
// places were found in the pictures. Another process draws most panels, so nothing else tells.
//
//   node scripts/platforms/ios-panels-measure.mjs
//
// Writes rules/controls/measured/ios-panels.v1.json and target/ios-panels/pictures from the pictures
// of an iPhone, and ipad-panels.v1.json and target/ipad-panels/pictures from those of an iPad.
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readPng, writePng } from "../../adapters/render-gpui/scripts/png.mjs";
import { colorOf, markIn } from "./picture-marks.mjs";
import { COLUMN_PLACES } from "./ios-column-places.mjs";
import { PANELS } from "./ios-panels-places.mjs";

const path = (relative) => fileURLToPath(new URL(`../../${relative}`, import.meta.url));
const TARGET = path("target/ios-panels/");
/// The screens, with the places that are read and the pixels of one point.
const SCREENS = {
  "ios-panels": { places: PANELS, scale: 3, device: "iPhone 17, 402 points wide," },
  "ipad-panels": { places: COLUMN_PLACES, scale: 2, device: "iPad Pro of 13 inches, 1032 points wide,", grip: { x: 1002, y: 1346, width: 27, height: 27 } },
};

/// The part of a picture inside a rect in points, as RGBA.
function cut(picture, scale, { x, y, width, height }) {
  const [left, top, wide, high] = [x, y, width, height].map((value) => Math.round(value * scale));
  const out = Buffer.alloc(wide * high * 4, 255);
  for (let row = 0; row < high; row += 1) {
    for (let column = 0; column < wide; column += 1) {
      const from = ((top + row) * picture.width + left + column) * picture.channels;
      for (let channel = 0; channel < 3; channel += 1) out[(row * wide + column) * 4 + channel] = picture.pixels[from + channel];
    }
  }
  return { wide, high, out };
}

/// What one picture shows at the places of its case. `page` is what the application has behind the
/// panel where iOS dims it, so that the picture does not show it.
function sceneOf(picture, scale, scheme, { frame, window, page, points = {}, marks = {}, words = {} }) {
  const named = (places, read) => Object.entries(places).map(([name, place]) => [name, read(place)]);
  return {
    window: page?.[scheme] ?? colorOf(picture, scale, frame, window),
    measured: Object.fromEntries([
      ...named(points, (place) => colorOf(picture, scale, frame, place)),
      ...named(marks, (place) => markIn(picture, scale, frame, place)),
      ...named(words, (place) => markIn(picture, scale, frame, place)).map(([name, mark]) => [`words.${name}`, mark]),
    ]),
  };
}

/// The picture of a case: a page may show several controls at once.
const screenOf = (id, { screen = id }, scheme) => `${TARGET}screens/${screen}-${scheme}.png`;

/// The cut with the page in place of the status bar, `rows` pixels high, which belongs to the device.
/// The last row above its end shows the page, also where a panel starts right under it.
function withoutStatusBar({ wide, high, out }, rows) {
  const under = out.subarray((rows - 1) * wide * 4, rows * wide * 4);
  for (let row = 0; row < rows; row += 1) under.copy(out, row * wide * 4);
  return { wide, high, out };
}

/// The picture of a screen without the grip with which iPadOS lets a person size the window: the page
/// at its start goes on over it.
function withoutGrip(picture, scale, grip) {
  if (!grip) return picture;
  const [left, top, wide, high] = [grip.x, grip.y, grip.width, grip.height].map((value) => value * scale);
  for (let row = top; row < top + high; row += 1) {
    const from = (row * picture.width + left - 1) * picture.channels;
    const page = picture.pixels.subarray(from, from + picture.channels);
    for (let column = left; column < left + wide; column += 1) page.copy(picture.pixels, (row * picture.width + column) * picture.channels);
  }
  return picture;
}

/// The weights of the system font by what UIKit answers for them.
const WEIGHTS = { 0: "regular", 0.23: "medium", 0.3: "semibold", 0.4: "bold" };
/// The labels of the panel as the UIKit host records them, in points from the corner of the panel.
function labelsIn(labels, corner) {
  const near = (value) => Math.round(value * 1000) / 1000;
  return labels.map(({ text, frame, size, weight }) => {
    const drawn = WEIGHTS[near(weight)];
    if (!drawn) throw new Error(`no name for the font weight ${weight} of ${text}`);
    return { text, frame: { ...frame, x: near(frame.x - corner.x), y: near(frame.y - corner.y) }, font: { pointSize: size, drawn } };
  });
}

/// The rect of a picture around a panel.
const around = ({ x, y, width, height }, margin) => ({ x: x - margin, y: y - margin, width: width + 2 * margin, height: height + 2 * margin });

function record([id, one], { scale, pictures, grip }) {
  const { frame, window: _window, page: _page, screen: _screen, statusBar = 0, points = {}, marks: _marks, words: _words, ...given } = one;
  const scenes = {};
  for (const scheme of SCHEMES) {
    const picture = withoutGrip(readPng(screenOf(id, one, scheme)), scale, grip);
    try {
      scenes[scheme] = sceneOf(picture, scale, scheme, one);
    } catch (error) {
      throw new Error(`${id} ${scheme}: ${error.message}`);
    }
    const { wide, high, out } = withoutStatusBar(cut(picture, scale, around(frame, one.margin ?? 0)), statusBar * scale);
    writePng(`${pictures}/${id}-${scheme}@${scale}x.png`, wide, high, out);
  }
  const { source, frame: told, labels } = JSON.parse(readFileSync(`${TARGET}screens/${one.screen ?? id}.json`, "utf8"));
  // iOS may place a panel between two pixels; the picture is cut at whole ones.
  const lower = Math.round((told.y - frame.y) * 1000) / 1000;
  const isSunk = lower > 0 && lower < 1;
  const places = Object.fromEntries(Object.entries(points).map(([name, [x, y]]) => [name, { x, y }]));
  // Where the panel stands on a picture of the whole screen, and its labels.
  const answered = { ...(statusBar ? { panel: told } : {}), ...(labels.length && !one.screen ? { labels: labelsIn(labels, frame) } : {}) };
  const parts = Object.keys(answered).length ? { parts: answered } : {};
  return [id, { source, states: [], ...given, ...parts, ...(isSunk ? { lower } : {}), geometry: { frame: { width: frame.width, height: isSunk ? told.height : frame.height } }, points: places, scenes }];
}

const SCHEMES = ["light", "dark"];

/// Records the cases of one screen. A panel that misses the picture of either appearance stays as it
/// was recorded.
function measure(name, { places, scale, device, grip }) {
  const [output, pictures] = [path(`rules/controls/measured/${name}.v1.json`), path(`target/${name}/pictures`)];
  rmSync(pictures, { recursive: true, force: true });
  mkdirSync(pictures, { recursive: true });
  const recorded = existsSync(output) ? JSON.parse(readFileSync(output, "utf8")).cases : {};
  const isTaken = (id) => SCHEMES.every((scheme) => existsSync(screenOf(id, places[id], scheme)));
  const known = Object.entries(places).filter(([id]) => isTaken(id) || recorded[id]);
  const cases = Object.fromEntries(known.map((entry) => (isTaken(entry[0]) ? record(entry, { scale, pictures, grip }) : [entry[0], recorded[entry[0]]])));
  const source = `Read by scripts/platforms/ios-panels-measure.mjs from pictures that scripts/platforms/ios-panels.mjs took of the screen of a simulated ${device} with iOS 26.5 in English`;
  writeFileSync(output, `${JSON.stringify({ schemaVersion: 1, source, cases }, null, 1)}\n`);
  const names = (test) => Object.keys(places).filter(test).join(", ") || "none";
  console.log(`${name}: read ${known.filter(([id]) => isTaken(id)).length} panels; kept as recorded: ${names((id) => !isTaken(id) && recorded[id])}; never taken: ${names((id) => !cases[id])}`);
}

for (const [name, screen] of Object.entries(SCREENS)) measure(name, screen);
