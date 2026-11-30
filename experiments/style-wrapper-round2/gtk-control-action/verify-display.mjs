import { pathToFileURL } from 'node:url';
import { verifyDisplayDirectory } from '../gtk-xwd.mjs';
import { ALL_MODES } from './score.mjs';

export function verifyControlActionDisplay(dir, options = {}) {
  return verifyDisplayDirectory(dir, {
    modes: ALL_MODES,
    ...options,
  });
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const dir = process.argv[2];
  if (!dir) {
    throw Error('usage: node verify-display.mjs <evidence-dir>');
  }
  const summary = verifyControlActionDisplay(dir);
  console.log(
    JSON.stringify({
      ok: summary.ok,
      frames: summary.frames,
      totalPixels: summary.totalPixels,
      differences: summary.differences,
    }),
  );
  if (!summary.ok) process.exitCode = 1;
}
