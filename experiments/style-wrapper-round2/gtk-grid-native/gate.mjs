import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));

export function parseVersion(text) {
  const match = String(text ?? '').match(/(\d+)\.(\d+)(?:\.(\d+))?/);
  if (!match) return null;
  return [Number(match[1]), Number(match[2]), Number(match[3] || 0)];
}

export function versionAtLeast(actual, minimum) {
  const left = parseVersion(actual);
  const right = parseVersion(minimum);
  if (!left || !right) return false;
  for (let index = 0; index < 3; index += 1) {
    if (left[index] > right[index]) return true;
    if (left[index] < right[index]) return false;
  }
  return true;
}

export function pinnedRequirements() {
  return JSON.parse(readFileSync(join(here, 'pinned-requirements.json'), 'utf8'));
}

export function evaluatePinned(installed) {
  const pinned = pinnedRequirements();
  const gaps = [];
  for (const [name, minimum] of Object.entries(pinned.requirements)) {
    const actual = installed?.[name] ?? null;
    if (!versionAtLeast(actual, minimum)) {
      gaps.push({ name, required: minimum, installed: actual });
    }
  }
  const gtk = installed?.gtk4 ?? null;
  return {
    pinnedVersion: pinned.version,
    pinnedCommit: pinned.commit,
    meson: pinned.meson,
    gtk,
    matchesPinnedGtk: parseVersion(gtk)?.join('.') === '4.24.1',
    canBuildPinned: gaps.length === 0,
    gaps,
    sourceBuildStarted: false,
  };
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const input = JSON.parse(readFileSync(process.argv[2], 'utf8'));
  const gate = evaluatePinned(input.installed ?? input);
  if (!gate.canBuildPinned) {
    const glib = gate.gaps.find((gap) => gap.name === 'glib-2.0');
    gate.blocker = glib
      ? `GTK ${gate.pinnedVersion} requires glib >= ${glib.required} and GLIB_VERSION_2_90. This image has glib ${glib.installed ?? 'unavailable'}. No user-local source build was started.`
      : `GTK ${gate.pinnedVersion} dependencies are short: ${gate.gaps.map((gap) => `${gap.name} ${gap.installed ?? 'missing'} < ${gap.required}`).join('; ')}. No user-local source build was started.`;
  }
  if (process.argv[3]) writeFileSync(process.argv[3], `${JSON.stringify(gate, null, 2)}\n`);
  console.log(JSON.stringify(gate));
}
