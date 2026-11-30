import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { decodePng, encodePng } from '../../renderer-geometry-visible/png.mjs';

const here = dirname(fileURLToPath(import.meta.url));

export function parseHexRgb(text) {
  const match = /^#([0-9a-f]{6})$/i.exec(String(text ?? ''));
  if (!match) throw Error(`invalid hex color: ${String(text)}`);
  return [
    Number.parseInt(match[1].slice(0, 2), 16),
    Number.parseInt(match[1].slice(2, 4), 16),
    Number.parseInt(match[1].slice(4, 6), 16),
  ];
}

export function renderAssetRgba(spec) {
  const { width, height, fieldColor, landmarks } = spec;
  const rgba = Buffer.alloc(width * height * 4);
  const fill = (x0, y0, w, h, rgb) => {
    for (let y = y0; y < y0 + h; y += 1) {
      for (let x = x0; x < x0 + w; x += 1) {
        if (x < 0 || y < 0 || x >= width || y >= height) {
          throw Error(`landmark out of bounds (${x}, ${y}) for ${width}x${height}`);
        }
        const i = (y * width + x) * 4;
        rgba[i] = rgb[0];
        rgba[i + 1] = rgb[1];
        rgba[i + 2] = rgb[2];
        rgba[i + 3] = 255;
      }
    }
  };
  fill(0, 0, width, height, parseHexRgb(fieldColor));
  const entries = Object.entries(landmarks);
  for (let i = 0; i < entries.length; i += 1) {
    const [nameA, a] = entries[i];
    const [ax, ay, aw, ah] = a.rect;
    for (let j = i + 1; j < entries.length; j += 1) {
      const [nameB, b] = entries[j];
      const [bx, by, bw, bh] = b.rect;
      const overlap = ax < bx + bw && ax + aw > bx && ay < by + bh && ay + ah > by;
      if (overlap) {
        throw Error(`overlapping landmarks ${nameA} and ${nameB}`);
      }
    }
  }
  for (const [, landmark] of entries) {
    const [x, y, w, h] = landmark.rect;
    fill(x, y, w, h, parseHexRgb(landmark.color));
  }
  return rgba;
}

function transformRgba(rgba, width, height, mode) {
  const out = Buffer.alloc(rgba.length);
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      const sx = mode === 'flipX' || mode === 'rot180' ? width - 1 - x : x;
      const sy = mode === 'flipY' || mode === 'rot180' ? height - 1 - y : y;
      const dst = (y * width + x) * 4;
      const src = (sy * width + sx) * 4;
      rgba.copy(out, dst, src, src + 4);
    }
  }
  return out;
}

export function verifyAssetAsymmetry(rgba, width, height) {
  assert.equal(rgba.equals(transformRgba(rgba, width, height, 'flipX')), false, 'asset must be X-asymmetric');
  assert.equal(rgba.equals(transformRgba(rgba, width, height, 'flipY')), false, 'asset must be Y-asymmetric');
  assert.equal(rgba.equals(transformRgba(rgba, width, height, 'rot180')), false, 'asset must be 180-deg asymmetric');
}

export function generateAssets(authoredPath = join(here, 'authored.json'), outRoot = here, { write = true } = {}) {
  const authored = JSON.parse(readFileSync(authoredPath, 'utf8'));
  const results = {};
  for (const [key, spec] of Object.entries(authored.assets)) {
    const rgba = renderAssetRgba(spec);
    verifyAssetAsymmetry(rgba, spec.width, spec.height);
    const png = encodePng(spec.width, spec.height, rgba);
    const decoded = decodePng(png);
    assert.equal(decoded.width, spec.width);
    assert.equal(decoded.height, spec.height);
    assert.ok(decoded.data.equals(rgba), `round-trip PNG mismatch for ${key}`);
    const sha256 = createHash('sha256').update(png).digest('hex');
    const assetId = `${key}#${sha256.slice(0, 16)}`;
    if (write) {
      const target = join(outRoot, spec.file);
      mkdirSync(dirname(target), { recursive: true });
      writeFileSync(target, png);
    }
    results[key] = {
      file: spec.file,
      width: spec.width,
      height: spec.height,
      bytes: png.length,
      sha256,
      assetId,
    };
  }
  return results;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const results = generateAssets();
  console.log(JSON.stringify(results, null, 2));
}
