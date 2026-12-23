// Reads the pictures that ios-panels.mjs took of the panels of iOS: cuts each panel out of the
// screen and records the colors, the marks and the texts it has at the places named here. The
// places were found in the pictures. Another process draws most panels, so nothing else tells.
//
//   node scripts/platforms/ios-panels-measure.mjs
//
// Writes rules/controls/measured/ios-panels.v1.json and target/ios-panels/pictures.
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readPng, writePng } from "../../adapters/render-gpui/scripts/png.mjs";
import { colorOf, markIn } from "./picture-marks.mjs";
import { PANELS } from "./ios-panels-places.mjs";

const path = (relative) => fileURLToPath(new URL(`../../${relative}`, import.meta.url));
const TARGET = path("target/ios-panels/");
const OUTPUT = path("rules/controls/measured/ios-panels.v1.json");
/// The pixels of one point on the screen of the simulated iPhone.
const SCALE = 3;

/// The part of a picture inside a rect in points, as RGBA.
function cut(picture, { x, y, width, height }) {
  const [left, top, wide, high] = [x, y, width, height].map((value) => Math.round(value * SCALE));
  const out = Buffer.alloc(wide * high * 4, 255);
  for (let row = 0; row < high; row += 1) {
    for (let column = 0; column < wide; column += 1) {
      const from = ((top + row) * picture.width + left + column) * picture.channels;
      for (let channel = 0; channel < 3; channel += 1) out[(row * wide + column) * 4 + channel] = picture.pixels[from + channel];
    }
  }
  return { wide, high, out };
}

/// What one picture shows at the places of its case.
function sceneOf(picture, { frame, window, points = {}, marks = {}, words = {} }) {
  const named = (places, read) => Object.entries(places).map(([name, place]) => [name, read(place)]);
  return {
    window: colorOf(picture, SCALE, frame, window),
    measured: Object.fromEntries([
      ...named(points, (place) => colorOf(picture, SCALE, frame, place)),
      ...named(marks, (place) => markIn(picture, SCALE, frame, place)),
      ...named(words, (place) => markIn(picture, SCALE, frame, place)).map(([name, mark]) => [`words.${name}`, mark]),
    ]),
  };
}

const isPresent = (id, scheme) => existsSync(`${TARGET}screens/${id}-${scheme}.png`);

function record([id, one]) {
  const { frame, window: _window, points = {}, marks: _marks, words: _words, ...given } = one;
  const scenes = {};
  for (const scheme of ["light", "dark"].filter((name) => isPresent(id, name))) {
    const picture = readPng(`${TARGET}screens/${id}-${scheme}.png`);
    try {
      scenes[scheme] = sceneOf(picture, one);
    } catch (error) {
      throw new Error(`${id} ${scheme}: ${error.message}`);
    }
    const { wide, high, out } = cut(picture, frame);
    writePng(`${TARGET}pictures/${id}-${scheme}@${SCALE}x.png`, wide, high, out);
  }
  const { source, frame: told } = JSON.parse(readFileSync(`${TARGET}screens/${id}.json`, "utf8"));
  // iOS may place a panel between two pixels; the picture is cut at whole ones.
  const lower = Math.round((told.y - frame.y) * 1000) / 1000;
  const isSunk = lower > 0 && lower < 1;
  const places = Object.fromEntries(Object.entries(points).map(([name, [x, y]]) => [name, { x, y }]));
  return [id, { source, states: [], ...given, ...(isSunk ? { lower } : {}), geometry: { frame: { width: frame.width, height: isSunk ? told.height : frame.height } }, points: places, scenes }];
}

rmSync(`${TARGET}pictures`, { recursive: true, force: true });
mkdirSync(`${TARGET}pictures`, { recursive: true });
const taken = Object.entries(PANELS).filter(([id]) => isPresent(id, "light") || isPresent(id, "dark"));
const cases = Object.fromEntries(taken.map(record));
const source = "Read by scripts/platforms/ios-panels-measure.mjs from pictures that scripts/platforms/ios-panels.mjs took of the screen of a simulated iPhone 17, 402 points wide, with iOS 26.5 in English";
writeFileSync(OUTPUT, `${JSON.stringify({ schemaVersion: 1, source, cases }, null, 1)}\n`);
console.log(`recorded ${Object.keys(cases).length} panels: ${Object.keys(PANELS).filter((id) => !cases[id]).join(", ") || "none"} not taken`);
