// Neutral plan and the negative alternate, both lowered through the registry.
// The Android test reads plan.fields. It does not invent the items, keys, or destination.
import { writeFileSync } from 'node:fs';
import { compile } from '../../platform-style-rules/registry.mjs';

const registry = compile();
const file = 'experiments/style-wrapper-round2/android-list-navigation/plan.mjs';
const viewports = [
  { width: 390, height: 844 },
  { width: 1440, height: 920 },
];

const pins = {
  composeBom: 'androidx.compose:compose-bom:2024.10.01',
  composeUi: '1.7.5',
  composeFoundation: '1.7.5',
  composeAnimation: '1.7.5',
  composeUiTest: '1.7.5',
  activityCompose: 'androidx.activity:activity-compose:1.9.3',
  navigationCompose: 'androidx.navigation:navigation-compose:2.8.5',
  navigationFragment: 'androidx.navigation:navigation-fragment:2.8.5',
  fragmentKtx: 'androidx.fragment:fragment-ktx:1.6.2',
  recyclerview: 'androidx.recyclerview:recyclerview:1.3.2',
  robolectric: 'org.robolectric:robolectric:4.16.1',
  sources: [
    'https://dl.google.com/dl/android/maven2/androidx/compose/compose-bom/2024.10.01/compose-bom-2024.10.01.pom',
    'https://dl.google.com/dl/android/maven2/androidx/navigation/navigation-compose/2.8.5/navigation-compose-2.8.5.pom',
    'https://dl.google.com/dl/android/maven2/androidx/navigation/navigation-fragment/2.8.5/navigation-fragment-2.8.5.pom',
    'https://dl.google.com/dl/android/maven2/androidx/recyclerview/recyclerview/1.3.2/recyclerview-1.3.2.pom',
  ],
};

function row(id, operation, values, assertion, negative, line) {
  const location = { file, line, id };
  const fact = registry.extract({ platform: 'compose', operation, values, location });
  if (fact.meaning !== id) throw new Error(`${id}: meaning ${fact.meaning || fact.diagnostics?.[0]?.code}`);
  const plan = registry.lower(fact, 'view');
  if (!plan.operation) throw new Error(`${id}: no view operation`);
  return {
    id,
    declaration: `${operation} ${JSON.stringify(values)}`,
    assertion,
    negative,
    fact,
    plan,
  };
}

const neutral = [
  row('list.items', 'LazyColumn', { items: ['Alpha', 'Beta', 'Gamma', 'Delta'], keys: ['a', 'b', 'c', 'd'] }, 'key a is placed and key d is outside a 30px viewport', 'no items', 50),
  row('navigation.destination', 'NavController.navigate', { destination: 'archive', arguments: { from: 'inbox' } }, 'back stack visits archive and returns to inbox', 'no navigate call', 51),
];
const negative = [
  row('list.items', 'LazyColumn', { items: [], keys: [] }, 'empty alternate realizes no keys', 'neutral keys', 54),
  row('navigation.destination', 'NavController.navigate', { destination: 'other', arguments: { from: 'spam' } }, 'alternate destination is other, not archive', 'archive from inbox', 55),
];

for (const item of neutral) {
  if (item.id === 'list.items' && item.plan.operation !== 'adapter-items') throw new Error(item.plan.operation);
  if (item.id === 'navigation.destination' && item.plan.operation !== 'navigate') throw new Error(item.plan.operation);
}

const document = {
  registry: 'experiments/platform-style-rules/registry.mjs',
  viewports,
  pins,
  neutral: { rows: neutral },
  negative: { rows: negative },
};
const destination = process.argv[2];
if (!destination) throw new Error('Usage: node plan.mjs OUT.json');
writeFileSync(destination, `${JSON.stringify(document, null, 2)}\n`);
console.log(`wrote ${destination} neutral=${neutral.length} negative=${negative.length}`);
