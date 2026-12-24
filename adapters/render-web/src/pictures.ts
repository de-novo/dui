// Writes the models of `fixtures/pictures`: one model per value of the style properties that
// have no generated cell. The comparison with Chrome reads them next to the cells; they are
// kept apart because `generate.ts` owns `fixtures/cells` and the render support table.
// The models of one property family share one set file, named as its cell set would be
// (`style.border.json` holds every `style.border*` picture), keyed by the picture's name;
// the images and fonts they load stay files of their own.
//   node dist/pictures.js [--check]
// --check fails when a file is missing or out of date and changes nothing.
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { adapterRoot } from "./cells.js";
import { cellSetName, compactJson } from "./fixture-store.js";
import { drawnPictures } from "./drawn-pictures.js";
import { boxPathPictures } from "./box-path-pictures.js";
import { painterPictures } from "./painter-pictures.js";
import { verticalPictures } from "./vertical-pictures.js";
import { lineStrutPictures } from "./line-strut-pictures.js";
import { scrollAnchorPictures } from "./scroll-anchor-pictures.js";
import { lengthSumPictures, trackSumPictures } from "./length-sum-pictures.js";
import { ratioLimitPictures } from "./ratio-limit-pictures.js";
import { files, el, div, span, picture, pictures, png, CHECKER } from "./picture-sets/kit.js";
import { textLinePictures } from "./picture-sets/text-lines.js";
import { writingBaselinePictures } from "./picture-sets/writing-baselines.js";
import { boxPictures } from "./picture-sets/boxes.js";
import { columnDividerPictures } from "./picture-sets/column-dividers.js";
import { depthBlendPictures } from "./picture-sets/depth-blend.js";
import { controlListPictures } from "./picture-sets/controls-lists.js";
import { vectorPictures } from "./picture-sets/vector.js";
import { layerPictures } from "./picture-sets/layers.js";
import { turnedGroupPictures } from "./picture-sets/turned-groups.js";
import { textPaintPictures } from "./picture-sets/text-paint.js";
import { columnPictures } from "./picture-sets/columns.js";
import { imagePictures } from "./picture-sets/images.js";
import { formulaPictures } from "./picture-sets/formulas.js";
import { symbolPictures } from "./picture-sets/symbols.js";
import { percentagesInEachOther } from "./picture-sets/percentages-in-each-other.js";
import { baselineRows } from "./picture-sets/baseline-rows.js";

textLinePictures();
writingBaselinePictures();
boxPictures();
columnDividerPictures();
depthBlendPictures();
controlListPictures();
vectorPictures();
layerPictures();
turnedGroupPictures();
textPaintPictures();
columnPictures();
imagePictures();
symbolPictures();
formulaPictures();
percentagesInEachOther();
baselineRows();
scrollAnchorPictures({ pictures, div });
boxPathPictures({ pictures, div });
verticalPictures({
  picture,
  div,
  el,
  image: {
    src: CHECKER,
    assetSrc: CHECKER,
    alt: "",
    intrinsicWidth: 5,
    intrinsicHeight: 4,
  },
});
{
  const colors = png(12, 8, (x, y) => [x * 23, y * 36, (x + y) % 2 ? 255 : 40]);
  const tile = `asset-${createHash("sha256").update(colors).digest("hex")}.png`;
  files.set(tile, colors);
  drawnPictures({ picture, div, tile });
}
painterPictures(
  { picture, div, span },
  {
    width: "80px",
    height: "50px",
    background: "#ddddff",
    borderWidth: "6px",
    borderStyle: "solid",
    borderColor: "#0000c0",
    boxShape: {
      kind: "clipShape",
      clips: [{ shape: { circle: { radius: { value: 50, unit: "percent" } } } }],
    },
    shadowX: "4px",
    shadowY: "4px",
    shadowBlur: "6px",
    shadowColor: "#00000080",
  },
  {
    width: "120px",
    height: "70px",
    background: "#2050d0",
    overflowX: "hidden",
    overflowY: "hidden",
    edgeCutoutEdge: "top",
    edgeCutoutRadius: "16px",
    edgeCutoutMargin: "4px",
    edgeCutoutFilletRadius: "8px",
  },
);
lineStrutPictures({ pictures, div });
for (const [property, name, style] of lengthSumPictures) picture(property, name, [div(style)]);
for (const [name, holder, items, content] of ratioLimitPictures) {
  const colors = ["#dd4444", "#44aa44", "#4466dd"];
  const boxes = items.map((item, at) =>
    div(
      { background: colors[at], ...item },
      content.map((style) => div(style)),
    ),
  );
  picture("aspectRatio", name, [
    div({ width: "240px", height: "160px", background: "#dddddd", ...holder }, boxes),
  ]);
}
for (const [property, name, style] of trackSumPictures) {
  const items = ["#dd4444", "#44aa44", "#4466dd", "#ddaa22"].map((background, at) =>
    div({ background }, [div({ width: `${26 + 9 * at}px`, height: `${14 + 8 * at}px` })]),
  );
  picture(property, name, [div({ display: "grid", background: "#dddddd", ...style }, items)]);
}

const dir = resolve(adapterRoot, "fixtures/pictures");
const check = process.argv.includes("--check");
const pictureCount = [...files.keys()].filter((name) => name.endsWith(".json")).length;
const stored = storedFiles();
mkdirSync(dir, { recursive: true });
const stale: string[] = readdirSync(dir).filter((name) => !stored.has(name));
if (!check) for (const name of stale) rmSync(resolve(dir, name));
for (const [name, content] of stored) {
  const path = resolve(dir, name);
  let old: Buffer | undefined;
  try {
    old = readFileSync(path);
  } catch {
    // A new picture.
  }
  if (old?.equals(Buffer.from(content))) continue;
  if (check) stale.push(name);
  else writeFileSync(path, content);
}
if (check && stale.length) {
  console.error(`fixtures/pictures is out of date (npm run pictures): ${stale.join(", ")}`);
  process.exit(1);
}
console.log(`${pictureCount} pictures in ${stored.size} files in fixtures/pictures`);

/** The files of the folder: the set files of the models, then the assets they load. */
function storedFiles(): Map<string, string | Buffer> {
  const sets = new Map<string, Record<string, unknown>>();
  const assets = new Map<string, string | Buffer>();
  for (const [name, content] of [...files].sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))) {
    if (!name.endsWith(".json")) {
      assets.set(name, content);
      continue;
    }
    const key = name.slice(0, -".json".length);
    const set = sets.get(cellSetName(key)) ?? {};
    set[key] = JSON.parse(content.toString());
    sets.set(cellSetName(key), set);
  }
  const out = new Map<string, string | Buffer>();
  for (const [file, models] of sets) {
    if (assets.has(file)) throw new Error(`${file}: a set file and an asset share the name`);
    out.set(file, `${compactJson({ schemaVersion: 1, models })}\n`);
  }
  for (const [name, content] of assets) out.set(name, content);
  return out;
}
