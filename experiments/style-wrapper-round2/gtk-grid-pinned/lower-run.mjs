import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { writeFixtures } from '../gtk-grid-native/lower.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const evidence = join(here, 'evidence');
const native = JSON.parse(readFileSync(join(evidence, 'native-placement.json'), 'utf8'));
const summary = writeFixtures(native, evidence);
writeFileSync(join(evidence, 'lower-summary.json'), `${JSON.stringify(summary, null, 2)}\n`);
console.log(JSON.stringify(summary));
