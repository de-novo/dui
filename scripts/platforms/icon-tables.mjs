// Builds rules/icons/*.v1.json: which code point each published icon name draws.
//   node scripts/platforms/icon-tables.mjs [--check] DIR
// DIR caches the pinned sources; a missing one is downloaded. --check only compares.
// Every table keeps the address, SHA-256 and license of what it was read from. The
// tables of icon fonts hold names and code points, never an outline.
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const raw = (repository, commit, path) =>
  `https://raw.githubusercontent.com/${repository}/${commit}/${path}`;
const flutter = (path) =>
  raw("flutter/flutter", "31362466d292b7be3d21fdc77555391dcde00c32", "packages/flutter/lib/src/" + path);
const material = (path) =>
  raw("google/material-design-icons", "10ecc14790612ca8fd164e3f4ffe9c16fc50d5b7", path);
const ANIMATED = [
  "add_event",
  "arrow_menu",
  "close_menu",
  "ellipsis_search",
  "event_add",
  "home_menu",
  "list_view",
  "menu_arrow",
  "menu_close",
  "menu_home",
  "pause_play",
  "play_pause",
  "search_ellipsis",
  "view_list",
];
const SOURCES = {
  "flutter-material.dart": [flutter("material/icons.dart"), "BSD-3-Clause"],
  "flutter-cupertino.dart": [flutter("cupertino/icons.dart"), "BSD-3-Clause"],
  "MaterialIcons.codepoints": [material("font/MaterialIcons-Regular.codepoints"), "Apache-2.0"],
  "MaterialIconsOutlined.codepoints": [material("font/MaterialIconsOutlined-Regular.codepoints"), "Apache-2.0"],
  "MaterialIconsRound.codepoints": [material("font/MaterialIconsRound-Regular.codepoints"), "Apache-2.0"],
  "MaterialIconsSharp.codepoints": [material("font/MaterialIconsSharp-Regular.codepoints"), "Apache-2.0"],
  "MaterialIconsTwoTone.codepoints": [material("font/MaterialIconsTwoTone-Regular.codepoints"), "Apache-2.0"],
  "MaterialSymbolsOutlined.codepoints": [
    material("variablefont/MaterialSymbolsOutlined%5BFILL,GRAD,opsz,wght%5D.codepoints"),
    "Apache-2.0",
  ],
  "winui-icons.json": [
    raw(
      "microsoft/WinUI-Gallery",
      "4b8855ba14c7c971feefae91abd5d2c86dfd9b5e",
      "WinUIGallery/Samples/Iconography/IconsData.json",
    ),
    "MIT",
  ],
  "uno-Symbol.cs": [
    raw(
      "unoplatform/uno",
      "3107addd0b08042eea686c8b91adc329690fd5c0",
      "src/Uno.UI/UI/Xaml/Controls/Symbol.cs",
    ),
    "Apache-2.0",
  ],
};
for (const name of ANIMATED)
  SOURCES[`${name}.g.dart`] = [flutter(`material/animated_icons/data/${name}.g.dart`), "BSD-3-Clause"];

const args = process.argv.slice(2);
const check = args[0] === "--check";
const dir = resolve(args[check ? 1 : 0] ?? "target/icon-sources");
mkdirSync(dir, { recursive: true });
const texts = {};
const sources = {};
for (const [name, [url, license]] of Object.entries(SOURCES)) {
  const file = join(dir, name);
  if (!existsSync(file)) {
    const response = await fetch(url);
    if (!response.ok) throw new Error(`${url}: ${response.status}`);
    writeFileSync(file, Buffer.from(await response.arrayBuffer()));
  }
  const bytes = readFileSync(file);
  texts[name] = bytes.toString("utf8");
  sources[name] = { url, sha256: createHash("sha256").update(bytes).digest("hex"), license };
}

/** `static const IconData name = IconData(0x…, …)` of a Dart icon class. */
function dartIcons(name) {
  const icons = new Map();
  const constant = /static const IconData (\w+)\s*=\s*IconData\(\s*(0x[0-9a-fA-F]+|\d+)\s*,([^)]*)\)/g;
  for (const [, icon, point, rest] of texts[name].matchAll(constant))
    icons.set(icon, { point: Number(point), mirrored: /matchTextDirection:\s*true/.test(rest) });
  const declared = texts[name].match(/static const IconData /g).length;
  if (icons.size !== declared) throw new Error(`${name}: read ${icons.size} of ${declared} icons`);
  return icons;
}

function codePoints(name) {
  const lines = texts[name].trim().split("\n").map((line) => line.trim().split(" "));
  return new Map(lines.map(([icon, point]) => [icon, Number.parseInt(point, 16)]));
}

const hex = (point) => (point === undefined ? "-" : point.toString(16));
const sorted = (entries) => Object.fromEntries([...entries].sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)));

/** One line per icon: its code point in each style, or one when all styles agree. */
function table(styles) {
  const names = new Set(styles.flatMap((icons) => [...icons.keys()]));
  return sorted(
    [...names].map((name) => {
      const points = styles.map((icons) => hex(icons.get(name)));
      return [name, new Set(points).size === 1 ? points[0] : points.join(" ")];
    }),
  );
}

function flutterMaterial() {
  const icons = dartIcons("flutter-material.dart");
  const suffixes = ["", "_outlined", "_rounded", "_sharp"];
  const styles = suffixes.map(() => new Map());
  const mirrored = [];
  for (const [name, { point, mirrored: turns }] of icons) {
    const style = Math.max(0, suffixes.findIndex((suffix) => suffix && name.endsWith(suffix)));
    styles[style].set(name.slice(0, name.length - suffixes[style].length), point);
    if (turns) mirrored.push(name);
  }
  return {
    set: "material-icons",
    sources: [sources["flutter-material.dart"]],
    fonts: suffixes.map(() => "MaterialIcons"),
    styles: ["filled", "outlined", "rounded", "sharp"],
    icons: table(styles),
    mirrored: mirrored.sort().join(" "),
  };
}

function cupertino() {
  const icons = dartIcons("flutter-cupertino.dart");
  return {
    set: "cupertino-icons",
    sources: [sources["flutter-cupertino.dart"]],
    fonts: ["CupertinoIcons"],
    package: "cupertino_icons",
    styles: ["regular"],
    icons: table([new Map([...icons].map(([name, { point }]) => [name, point]))]),
    mirrored: [...icons].filter(([, icon]) => icon.mirrored).map(([name]) => name).sort().join(" "),
  };
}

function materialFonts() {
  const files = ["", "Outlined", "Round", "Sharp", "TwoTone"].map((style) => `MaterialIcons${style}.codepoints`);
  return {
    set: "material-icons",
    sources: files.map((name) => sources[name]),
    fonts: ["Material Icons", "Material Icons Outlined", "Material Icons Round", "Material Icons Sharp", "Material Icons Two Tone"],
    styles: ["filled", "outlined", "rounded", "sharp", "twotone"],
    icons: table(files.map(codePoints)),
  };
}

function materialSymbols() {
  // The three fonts have the same names, code points and variation axes.
  return {
    set: "material-symbols",
    sources: [sources["MaterialSymbolsOutlined.codepoints"]],
    fonts: ["Material Symbols Outlined", "Material Symbols Rounded", "Material Symbols Sharp"],
    styles: ["outlined", "rounded", "sharp"],
    axes: { FILL: [0, 1], GRAD: [-50, 200], opsz: [20, 48], wght: [100, 700] },
    icons: table([codePoints("MaterialSymbolsOutlined.codepoints")]),
  };
}

function segoe() {
  const icons = JSON.parse(texts["winui-icons.json"]);
  const members = [...texts["uno-Symbol.cs"].matchAll(/^\s*(\w+)\s*=\s*(\d+)/gm)];
  return {
    set: "segoe-fluent-icons",
    sources: [sources["winui-icons.json"], sources["uno-Symbol.cs"]],
    fonts: ["Segoe Fluent Icons", "Segoe MDL2 Assets"],
    styles: ["regular"],
    icons: sorted(icons.map(({ Name, Code }) => [Name, Code.toLowerCase()])),
    symbols: sorted(members.map(([, name, point]) => [name, Number(point).toString(16)])),
  };
}

/**
 * `AnimatedIcons` are paths with one value per frame. The table keeps the first and the last
 * frame, the two settled states of the animation (progress 0 and 1).
 */
function animated() {
  const round = (text) => String(Math.round(Number(text) * 1000) / 1000);
  const icon = (name) => {
    const text = texts[`${name}.g.dart`];
    const [, width, height] = text.match(/_AnimatedIconData\(Size\(([\d.]+), ([\d.]+)\)/);
    const frames = { size: [Number(width), Number(height)], start: [], end: [] };
    if (/matchTextDirection:\s*true/.test(text)) frames.mirrored = true;
    for (const path of text.split("_PathFrames(").slice(1)) {
      const opacities = path.match(/opacities: <double>\[([^\]]*)\]/)[1].match(/[\d.e-]+/g);
      const commands = [...path.matchAll(/_Path(MoveTo|CubicTo|LineTo|Close)\(([^\]]*(?:\][^\]_]*)*)/g)];
      for (const [state, at] of [["start", 0], ["end", -1]]) {
        const opacity = Number(round(opacities.at(at)));
        if (opacity === 0) continue;
        const data = commands.map(([, command, lists]) => {
          const points = lists.split("<Offset>[").slice(1).map((list) => {
            const offsets = [...list.matchAll(/Offset\(([-\d.e]+), ([-\d.e]+)\)/g)];
            const [, x, y] = offsets.at(at);
            return `${round(x)} ${round(y)}`;
          });
          return { MoveTo: "M", CubicTo: "C", LineTo: "L", Close: "Z" }[command] + points.join(" ");
        });
        frames[state].push({ data: data.join(""), ...(opacity < 1 ? { opacity } : {}) });
      }
    }
    return [name, frames];
  };
  return {
    set: "flutter-animated-icons",
    sources: ANIMATED.map((name) => sources[`${name}.g.dart`]),
    icons: sorted(ANIMATED.map(icon)),
  };
}

const TABLES = {
  "flutter-animated-icons": animated,
  "flutter-material-icons": flutterMaterial,
  "cupertino-icons": cupertino,
  "material-icons": materialFonts,
  "material-symbols": materialSymbols,
  "segoe-icons": segoe,
};
const out = fileURLToPath(new URL("../../rules/icons/", import.meta.url));
let stale = false;
for (const [name, build] of Object.entries(TABLES)) {
  const text = JSON.stringify({ schemaVersion: 1, ...build() }, null, 1) + "\n";
  const file = join(out, `${name}.v1.json`);
  if (check) {
    if (existsSync(file) && readFileSync(file, "utf8") === text) continue;
    console.error(`${file} is out of date`);
    stale = true;
  } else writeFileSync(file, text);
}
if (stale) process.exit(1);
