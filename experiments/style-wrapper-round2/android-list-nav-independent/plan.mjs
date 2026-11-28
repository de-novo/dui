// Frozen Compose declarations are written first and are not the result of lower().
// View arms read compile().extract then lower() plan.fields only.
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { compile } from '../../platform-style-rules/registry.mjs';

const registry = compile();
const file = 'experiments/style-wrapper-round2/android-list-nav-independent/plan.mjs';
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
  junit: 'junit:junit:4.13.2',
  coverage: 'Measurements cover only these pinned AndroidX, Robolectric, and locked transitive versions.',
};

function sha256(path) {
  return createHash('sha256').update(readFileSync(path)).digest('hex');
}

function copy(value) {
  if (Array.isArray(value)) return value.map(copy);
  if (value && typeof value === 'object') {
    return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, copy(item)]));
  }
  return value;
}

function freeze(value) {
  if (value && typeof value === 'object' && !Object.isFrozen(value)) {
    for (const item of Object.values(value)) freeze(item);
    Object.freeze(value);
  }
  return value;
}

const authored = freeze({
  list: {
    items: ['Alpha', 'Beta', 'Gamma', 'Delta'],
    keys: ['a', 'b', 'c', 'd'],
    insertion: { index: 1, key: 'e', caption: 'Epsilon' },
  },
  navigation: {
    start: 'inbox',
    destination: 'archive',
    arguments: { from: 'inbox' },
  },
});
const authoredSnapshot = JSON.stringify(authored);

function viewPlan(id, operation, values, line) {
  const location = { file, line, id };
  const fact = registry.extract({ platform: 'compose', operation, values: copy(values), location });
  if (fact.meaning !== id) throw new Error(`${id}: ${JSON.stringify(fact.diagnostics || fact)}`);
  const plan = registry.lower(fact, 'view');
  if (!plan.operation || !plan.fields) throw new Error(`${id}: ${JSON.stringify(plan.diagnostics || plan)}`);
  return { fact, plan };
}

const baselineList = viewPlan('list.items', 'LazyColumn', {
  items: authored.list.items,
  keys: authored.list.keys,
}, 78);
const baselineNav = viewPlan('navigation.destination', 'NavController.navigate', {
  destination: authored.navigation.destination,
  arguments: authored.navigation.arguments,
}, 83);
const planKeys = viewPlan('list.items', 'LazyColumn', {
  items: authored.list.items,
  keys: ['p', 'q', 'r', 's'],
}, 88);
const planDestination = viewPlan('navigation.destination', 'NavController.navigate', {
  destination: 'other',
  arguments: { from: 'spam' },
}, 93);

if (JSON.stringify(authored) !== authoredSnapshot) throw new Error('lower() mutated the authored declarations');
if (baselineList.plan.operation !== 'adapter-items') throw new Error(baselineList.plan.operation);
if (baselineNav.plan.operation !== 'navigate') throw new Error(baselineNav.plan.operation);
if (planKeys.plan.operation !== 'adapter-items') throw new Error(planKeys.plan.operation);
if (planDestination.plan.operation !== 'navigate') throw new Error(planDestination.plan.operation);
if (JSON.stringify(planKeys.plan.fields.items) !== JSON.stringify(authored.list.items)) {
  throw new Error('plan-keys changed captions');
}
if (JSON.stringify(planKeys.plan.fields.keys) === JSON.stringify(authored.list.keys)) {
  throw new Error('plan-keys did not alter keys');
}
if (authored.navigation.destination !== 'archive' || authored.navigation.arguments.from !== 'inbox') {
  throw new Error('authored navigation reference moved');
}
if (planDestination.plan.fields.destination === authored.navigation.destination) {
  throw new Error('plan destination was not independent');
}
if (baselineList.plan.fields.items === authored.list.items || baselineList.plan.fields.keys === authored.list.keys) {
  throw new Error('baseline plan.fields aliases authored arrays');
}

const lockPath = new URL('./gradle.lockfile', import.meta.url);
const priorLock = new URL('../android-list-navigation/gradle.lockfile', import.meta.url);
const lockSha = sha256(lockPath);
const priorLockSha = sha256(priorLock);
if (lockSha !== priorLockSha) throw new Error('gradle.lockfile is not the prior list-navigation lock');
const lockText = readFileSync(lockPath, 'utf8');
for (const needle of [
  'androidx.compose:compose-bom:2024.10.01',
  'androidx.activity:activity-compose:1.9.3',
  'androidx.navigation:navigation-compose:2.8.5',
  'androidx.navigation:navigation-fragment:2.8.5',
  'androidx.fragment:fragment-ktx:1.6.2',
  'androidx.recyclerview:recyclerview:1.3.2',
  'org.robolectric:robolectric:4.16.1',
  'junit:junit:4.13.2',
  'androidx.compose.ui:ui:1.7.5',
]) {
  if (!lockText.includes(needle)) throw new Error(`lock missing ${needle}`);
}

const paint = {
  scenes: sha256(new URL('../android-list-navigation/src/test/java/sh/dui/listnav/Scenes.kt', import.meta.url)),
  measure: sha256(new URL('../android-list-navigation/src/test/java/sh/dui/listnav/Measure.kt', import.meta.url)),
  routeFragment: sha256(new URL('../android-list-navigation/src/main/java/sh/dui/listnav/RouteFragment.kt', import.meta.url)),
};

export function buildDocument() {
  return {
    registry: 'experiments/platform-style-rules/registry.mjs',
    nativeEquivalent: {
      name: 'Android View/Fragment',
      list: 'RecyclerView stable item ids',
      navigation: 'NavHostFragment and RouteFragment',
      sentence: 'The named native equivalent of UIKit in this v1 is Android View for list items and Fragment for navigation.',
    },
    viewports,
    pins,
    lock: {
      file: 'experiments/style-wrapper-round2/android-list-nav-independent/gradle.lockfile',
      sha256: lockSha,
      priorFile: 'experiments/style-wrapper-round2/android-list-navigation/gradle.lockfile',
      priorSha256: priorLockSha,
      equal: lockSha === priorLockSha,
    },
    paintSources: paint,
    oracle: {
      independent: true,
      nonblank: 'A pixel counts when any RGB channel is below 250. The counter reads the bitmap only.',
      mismatch: 'A pixel differs when the maximum absolute RGB channel delta is greater than 20.',
      synthetic: 'A 1x1 white bitmap counts 0 and a 1x1 black bitmap counts 1.',
      listCrop: { xDp: 8, yDp: 8, widthDp: 100, heightDp: 30 },
      navCrop: { xDp: 8, yDp: 8, widthDp: 160, heightDp: 90 },
    },
    marker: {
      policy: 'Measure the mark RouteCard and RouteFragment already paint. Do not reorder modifiers or margins to shrink the difference.',
      priorNavigated: {
        pixels: 224,
        maxDelta: 233,
        box: [0, 0, 19, 19],
        composeWhite: [0, 0, 16, 16],
        viewWhite: [4, 4, 16, 16],
        center: [22, 116, 92],
      },
      priorInitial: {
        pixels: 512,
        box: [0, 0, 19, 85],
        composeWhite: [0, 0, 16, 16],
        viewWhite: [4, 70, 16, 16],
      },
      priorAlternate: { pixels: 0, white: [140, 70, 16, 16] },
      composePaint: 'Scenes.kt RouteCard. archive and inbox use size(16.dp).background(white) and then offset. other uses offset and then that mark.',
      viewPaint: 'RouteFragment adds a 16dp white child. archive margins are 4,4. inbox margins are 4,70. other uses bottom and end margins of 4, which lands at (140,70) in the 160x90 slot.',
    },
    authored,
    arms: {
      baseline: {
        list: {
          view: baselineList,
          viewInsertion: { index: 1, key: 'e', caption: 'Epsilon', source: 'plan.probe' },
        },
        navigation: { view: baselineNav },
      },
      'plan-keys': {
        captionsConstant: true,
        list: {
          view: planKeys,
          viewInsertion: { index: 1, key: 'z', caption: 'Epsilon', source: 'plan.probe' },
        },
      },
      'plan-destination': {
        authoredReferenceFixed: true,
        navigation: { view: planDestination },
      },
    },
  };
}

const destination = process.argv[2];
if (destination) {
  const document = buildDocument();
  writeFileSync(destination, `${JSON.stringify(document, null, 2)}\n`);
  console.log(`wrote ${destination} authored-keys=${authored.list.keys.join(',')} plan-keys=${planKeys.plan.fields.keys.join(',')}`);
}
