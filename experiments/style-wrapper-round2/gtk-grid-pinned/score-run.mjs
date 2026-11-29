import { createHash } from 'node:crypto';
import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { decodePng, scoreEvidence, writePlate } from '../gtk-grid-native/score.mjs';
import { diffBox, expectTexture } from './compare.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const evidence = join(here, 'evidence');
const viewports = [
  { width: 390, height: 844 },
  { width: 1440, height: 920 },
];

function readJson(name) {
  const path = join(evidence, name);
  if (!existsSync(path)) return null;
  return JSON.parse(readFileSync(path, 'utf8'));
}

function sha256(path) {
  return createHash('sha256').update(readFileSync(path)).digest('hex');
}

function frame(name) {
  const path = join(evidence, 'png', name);
  if (!existsSync(path)) return null;
  const decoded = decodePng(readFileSync(path));
  return { ...decoded, path, sha256: sha256(path) };
}

const base = scoreEvidence(evidence);
const comparisons = [];
for (const scale of [1, 2]) {
  for (const viewport of viewports) {
    const source = frame(`source-s${scale}-${viewport.width}.png`);
    const target = frame(`s${scale}-target-${viewport.width}.png`);
    const changed = frame(`s${scale}-changed-${viewport.width}.png`);
    const repeatFrame = frame(`s${scale}-target-${viewport.width}-repeat.png`);
    const sourceDiff = source && target ? diffBox(source, target) : { ok: false, code: 'missing-frame' };
    const changedDiff = target && changed ? diffBox(target, changed) : { ok: false, code: 'missing-frame' };
    const repeatDiff = target && repeatFrame ? diffBox(target, repeatFrame) : { ok: false, code: 'missing-frame' };
    comparisons.push({
      scale,
      width: viewport.width,
      height: viewport.height,
      source: source && { sha256: source.sha256, width: source.width, height: source.height },
      target: target && { sha256: target.sha256, width: target.width, height: target.height },
      changed: changed && { sha256: changed.sha256, width: changed.width, height: changed.height },
      repeat: repeatFrame && { sha256: repeatFrame.sha256, width: repeatFrame.width, height: repeatFrame.height },
      dimensions: {
        source: Boolean(source && expectTexture(source, viewport.width, viewport.height, scale)),
        target: Boolean(target && expectTexture(target, viewport.width, viewport.height, scale)),
        changed: Boolean(changed && expectTexture(changed, viewport.width, viewport.height, scale)),
        repeat: Boolean(repeatFrame && expectTexture(repeatFrame, viewport.width, viewport.height, scale)),
      },
      sourceTarget: sourceDiff,
      changedSpan: changedDiff,
      repeatMatch: repeatDiff,
      exactSourceTarget: Boolean(source && target && source.sha256 === target.sha256),
    });
  }
}

const scales = [1, 2].map((scale) => readJson(`scale-${scale}.json`)).filter(Boolean);
const toolkit = scales.length === 2 && scales.every((scale) => scale.gtk?.version === '4.24.1' && scale.supported === true);
const linkedOk = scales.every((scale) => scale.linked?.loadedGtkDiffersFromHost === true && (scale.linked?.maps ?? []).some((row) => row.path?.includes('libgtk-4')));
const four = comparisons.length === 4 && comparisons.every((row) => (
  row.dimensions.source && row.dimensions.target && row.dimensions.changed && row.dimensions.repeat
  && row.sourceTarget.ok && row.sourceTarget.overThreshold === 0
  && row.changedSpan.nonzero === true
  && row.repeatMatch.ok && row.repeatMatch.overThreshold === 0
));
const pinned = Boolean(base.ok && base.pinned4241 && toolkit && linkedOk && four);

if (base.ok) {
  try {
    base.plates = writePlate(evidence, base);
  } catch (error) {
    base.plateError = String(error);
  }
}

const pngHashes = {};
const pngDir = join(evidence, 'png');
if (existsSync(pngDir)) {
  for (const name of readdirSync(pngDir).filter((name) => name.endsWith('.png')).sort()) {
    pngHashes[name] = sha256(join(pngDir, name));
  }
}

const report = {
  ...base,
  pinned4241: pinned,
  ok: pinned,
  role: pinned ? 'pinned-4.24.1' : (base.gtkVersion === '4.24.1' ? 'pinned-incomplete' : base.role),
  toolkit,
  linkedOk,
  fourCases: four,
  comparisons,
  pngSha256: pngHashes,
  lower: readJson('lower-summary.json'),
};
writeFileSync(join(evidence, 'report.json'), `${JSON.stringify(report, null, 2)}\n`);
console.log(JSON.stringify({
  ok: report.ok,
  pinned4241: report.pinned4241,
  gtkVersion: report.gtkVersion,
  toolkit,
  linkedOk,
  fourCases: four,
  scoredSampleCount: report.limits?.scoredSampleCount ?? 0,
}));
if (!report.ok) process.exitCode = 1;
