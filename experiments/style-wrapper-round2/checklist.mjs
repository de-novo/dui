import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {rules} from '../platform-style-rules/table.mjs';
import {rows as fixtures} from '../run39-rule-fixtures/fixtures.mjs';

// The acceptance population is fixed even if a platform JSON or fixture disappears.
const platforms = {
  'Web (390/1440)': ['web'],
  'iOS': ['swiftui', 'uikit'],
  'Android': ['compose', 'view'],
  'macOS': ['macos-swiftui', 'appkit'],
};
const meaningIds = rules.map(row => row.id);
assert.equal(new Set(meaningIds).size, 16, 'v1 requires 16 distinct meanings');
assert.deepEqual([...meaningIds].sort(), fixtures.map(row => row.id).sort(), 'fixture inventory');
for (const {id, platforms: cells} of rules) {
  for (const toolkit of Object.values(platforms).flat()) {
    for (const key of ['read', 'draw', 'loss']) {
      assert.ok(typeof cells[toolkit]?.[key] === 'string' && cells[toolkit][key].trim(),
        `${id}/${toolkit} has no ${key}`);
    }
  }
}

function readLedger(language) {
  const url = new URL(`../../docs/${language}/style-mapping-v1-checklist.md`, import.meta.url);
  const lines = readFileSync(url, 'utf8').split(/\r?\n/);
  const start = lines.findIndex(line => line.startsWith('| ID |'));
  assert.ok(start >= 0, `${language}: missing ledger`);
  const cells = line => line.slice(1, -1).split('|').map(value => value.trim());
  assert.deepEqual(cells(lines[start]), ['ID', ...Object.keys(platforms)], `${language}: platform columns`);
  const ledger = new Map();
  for (const line of lines.slice(start + 2)) {
    if (!line.startsWith('|')) break;
    const [id, ...outcomes] = cells(line);
    assert.ok(!ledger.has(id), `${language}: duplicate ${id}`);
    assert.equal(outcomes.length, Object.keys(platforms).length, id);
    for (const outcome of outcomes) {
      assert.match(outcome, /^(?:—|[PLC](?: \d+\/\d+)?)$/, `${language}: ${id} '${outcome}'`);
    }
    ledger.set(id, outcomes);
  }
  assert.deepEqual([...ledger.keys()].sort(), [...meaningIds].sort(), `${language}: ledger IDs`);
  return ledger;
}

const ledger = readLedger('en');
assert.deepEqual(readLedger('ko'), ledger, 'English and Korean ledger cells disagree');
if (process.argv.includes('--evidence')) {
  const {verifyEvidence} = await import('./ledger-evidence.mjs');
  verifyEvidence(ledger);
}
for (const [index, platform] of Object.keys(platforms).entries()) {
  const counts = {P:0, L:0, C:0, '—':0};
  for (const outcomes of ledger.values()) counts[outcomes[index][0]]++;
  console.log(`${platform}: ${counts.P} pass, ${counts.L} diagnosed loss, ${counts.C} controls, ${counts['—']} pending`);
}
