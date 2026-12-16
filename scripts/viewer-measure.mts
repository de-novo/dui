// Explicit offline verification. Neither a replay nor image similarity proves visibility.
import { createHash } from "node:crypto";
import { readFileSync, statSync, realpathSync } from "node:fs";
import { dirname, resolve, sep } from "node:path";
import { crc32 } from "node:zlib";
import { decodePng, type PngImage } from "../adapters/render-web/src/png.ts";

type Raw = Record<string, any>;
const digest = (v: unknown) => typeof v === "string" && /^[0-9a-f]{64}$/.test(v);
function check(ok: unknown, message: string): asserts ok {
  if (!ok) throw new Error(message);
}

// A single scale, 11x11 Gaussian window, sigma 1.5. Compute separable
// means of x, y, x*x, y*y and x*y, retaining just eleven horizontal rows.
const weights = Array.from({ length: 11 }, (_, i) => Math.exp(-((i - 5) ** 2) / 4.5));
const sum = weights.reduce((a, b) => a + b);
const kernel = weights.map((w) => w / sum);
function luminance(img: PngImage) {
  const { data, width, height } = img;
  check(data.length === width * height * 4, "Invalid RGBA buffer");
  const values = new Float64Array(width * height);
  let contrast = false;
  for (let i = 0; i < values.length; i++) {
    const j = i * 4;
    check(data[j + 3] === 255, "Expected opaque captures");
    values[i] = (299 * data[j] + 587 * data[j + 1] + 114 * data[j + 2]) / 1000;
    if (values[i] !== values[0]) contrast = true;
  }
  check(contrast, "Uniform capture has no comparable content");
  return values;
}
export function similarity(left: PngImage, right: PngImage) {
  const { width, height } = left;
  check(
    width === right.width && height === right.height && width >= 11 && height >= 11,
    "Misaligned captures",
  );
  const a = luminance(left),
    b = luminance(right);
  const cols = width - 10;
  const lines = Array.from({ length: 11 }, () => new Float64Array(cols * 5));
  let total = 0;
  for (let row = 0; row < height; row++) {
    const line = lines[row % 11];
    line.fill(0);
    for (let col = 0; col < cols; col++) {
      const pos = col * 5;
      for (let i = 0; i < 11; i++) {
        const p = row * width + col + i,
          x = a[p],
          y = b[p],
          w = kernel[i];
        line[pos] += w * x;
        line[pos + 1] += w * y;
        line[pos + 2] += w * x * x;
        line[pos + 3] += w * y * y;
        line[pos + 4] += w * x * y;
      }
    }
    if (row < 10) continue;
    for (let pos = 0; pos < line.length; pos += 5) {
      let x = 0,
        y = 0,
        xx = 0,
        yy = 0,
        xy = 0;
      for (let j = 0; j < 11; j++) {
        const l = lines[(row - 10 + j) % 11],
          w = kernel[j];
        x += l[pos] * w;
        y += l[pos + 1] * w;
        xx += l[pos + 2] * w;
        yy += l[pos + 3] * w;
        xy += l[pos + 4] * w;
      }
      const c1 = 2.55 ** 2,
        c2 = 7.65 ** 2;
      total +=
        ((2 * x * y + c1) * (2 * (xy - x * y) + c2)) /
        ((x * x + y * y + c1) * (xx - x * x + yy - y * y + c2));
    }
  }
  return Math.max(0, Math.min(1, total / (cols * (height - 10))));
}

function capture(root: string, side: Raw, size: Raw) {
  check(digest(side?.sha256) && typeof side.image === "string", "Missing image identity");
  const path = realpathSync(resolve(root, side.image));
  check(path.startsWith(root + sep), "Image outside measurement directory");
  const st = statSync(path);
  check(st.isFile() && st.size <= 16 * 1024 * 1024, "Invalid capture size");
  const bytes = readFileSync(path);
  check(createHash("sha256").update(bytes).digest("hex") === side.sha256, "Changed capture");
  // Check the pinned dimensions before allocating decoded pixels. Do not
  // silently composite alpha, animation or a palette onto a chosen background.
  check(
    bytes.subarray(0, 8).equals(Buffer.from("89504e470d0a1a0a", "hex")),
    "Invalid PNG signature",
  );
  let offset = 8,
    done = false;
  while (offset < bytes.length) {
    check(offset + 12 <= bytes.length, "Incomplete PNG chunk");
    const length = bytes.readUInt32BE(offset),
      end = offset + 8 + length;
    const name = bytes.toString("latin1", offset + 4, offset + 8);
    check(
      end + 4 <= bytes.length && crc32(bytes.subarray(offset + 4, end)) === bytes.readUInt32BE(end),
      "Corrupt PNG",
    );
    if (offset === 8)
      check(
        name === "IHDR" &&
          length === 13 &&
          bytes.readUInt32BE(16) === size.width &&
          bytes.readUInt32BE(20) === size.height &&
          bytes[26] === 0 &&
          bytes[27] === 0,
        "Capture viewport mismatch",
      );
    else check(!["IHDR", "acTL", "tRNS"].includes(name), "Unsupported PNG chunk");
    offset = end + 4;
    if (name === "IEND") {
      done = length === 0;
      break;
    }
  }
  check(done && offset === bytes.length, "Incomplete PNG");
  return { image: decodePng(bytes), file: st };
}
const axes = ["x", "y", "width", "height"];
function rectangle(boxes: Raw[], id: string, viewport: Raw) {
  const found = boxes.filter((b) => b?.id === id);
  if (found.length !== 1) return;
  const item = found[0];
  if (
    axes.every((k) => Number.isFinite(item[k])) &&
    item.width > 0 &&
    item.height > 0 &&
    item.x < viewport.width &&
    item.y < viewport.height &&
    item.x + item.width > 0 &&
    item.y + item.height > 0
  )
    return item;
}
export function compare(assessment: Raw, pairs: Raw, directory: string) {
  check(
    assessment.version === 1 &&
      pairs.version === 1 &&
      digest(assessment.campaign) &&
      assessment.campaign === pairs.campaign,
    "Campaign mismatch",
  );
  const available = new Map<string, Raw>();
  for (const item of assessment.cases) {
    if (!digest(item.evidenceKey)) continue;
    check(!available.has(item.evidenceKey), "Duplicate assessment case");
    available.set(item.evidenceKey, item);
  }
  const root = realpathSync(directory);
  check(Array.isArray(pairs.cases) && pairs.cases.length > 0, "Missing capture pairs");
  const cases = pairs.cases.map((pair: Raw) => {
    const { evidenceKey, reference, viewer } = pair;
    const item = available.get(evidenceKey);
    check(item && available.delete(evidenceKey), "Unknown or duplicate replay");
    check(
      [
        [390, 844],
        [768, 1024],
        [1440, 920],
      ].some(([w, h]) => item.width === w && item.height === h),
      "Invalid viewport",
    );
    const ids = item.probes;
    check(
      Array.isArray(ids) &&
        ids.length &&
        ids.every((id) => typeof id === "string" && id.trim()) &&
        new Set(ids).size === ids.length,
      "Expected preselected probes",
    );
    check(Array.isArray(reference?.boxes) && Array.isArray(viewer?.boxes), "Missing box lists");
    const geometryErrorsPx = ids.map((id) => {
      const a = rectangle(reference.boxes, id, item),
        b = rectangle(viewer.boxes, id, item);
      if (!a || !b) return null;
      const delta = Math.max(...axes.map((k) => Math.abs(a[k] - b[k])));
      return Number.isFinite(delta) ? delta : null;
    });
    const left = capture(root, reference, item);
    const right = capture(root, viewer, item);
    check(
      left.file.dev !== right.file.dev || left.file.ino !== right.file.ino,
      "Expected separate image files",
    );
    const ssim = similarity(left.image, right.image);
    return {
      evidenceKey,
      probes: ids,
      geometryErrorsPx,
      ssim,
      referenceSha256: reference.sha256,
      viewerSha256: viewer.sha256,
    };
  });
  return { version: 1, campaign: assessment.campaign, cases };
}
if (import.meta.main) {
  const [file, pairs, ...extra] = process.argv.slice(2);
  check(
    file && pairs && !extra.length,
    "Usage: node scripts/viewer-measure.mts ASSESSMENT.json PAIRS.json",
  );
  const read = (p: string) => JSON.parse(readFileSync(p, "utf8"));
  console.log(JSON.stringify(compare(read(file), read(pairs), dirname(resolve(pairs))), null, 2));
}
