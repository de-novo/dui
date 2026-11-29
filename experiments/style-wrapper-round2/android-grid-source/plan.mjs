import { writeFileSync } from 'node:fs';
import { compile } from '../../platform-style-rules/registry.mjs';
import { rules } from '../../platform-style-rules/table.mjs';

const registry = compile();
const file = 'experiments/style-wrapper-round2/android-grid-source/plan.mjs';

const visuals = {
  origin: { x: 8, y: 8 },
  cell: { width: 54, height: 18 },
  gap: 0,
  colors: { span: '#921c36', b: '#16745c', c: '#1d4e89' },
};

const pins = {
  composeBom: 'androidx.compose:compose-bom:2026.11.01',
  foundationLayout: 'androidx.compose.foundation:foundation-layout:1.13.0',
  foundationLayoutAndroid: 'androidx.compose.foundation:foundation-layout-android:1.13.0',
  kotlinStdlibRequiredByPom: '2.2.20',
  agp: '9.1.1',
  publishedAgp91: ['9.1.0', '9.1.1'],
  rejectedUnpublishedAgp: '9.1.2',
  gradleRequiredByAgp: '9.3.1',
  jdkMinimum: '17',
  compileSdk: '37.1',
  minCompileSdkFromAar: 37,
  minCompileMinorSdkFromAar: 1,
  minAndroidGradlePluginFromAar: '9.1.0',
  robolectric: '4.16.1',
  sdk: 33,
  rejectedBom: 'androidx.compose:compose-bom:2024.10.01',
  rejectedFoundationLayout: '1.7.5',
  rejectedSubstitute: 'LazyVerticalGrid',
};

const sources = {
  bom: 'https://dl.google.com/dl/android/maven2/androidx/compose/compose-bom/2026.11.01/compose-bom-2026.11.01.pom',
  layoutPom: 'https://dl.google.com/dl/android/maven2/androidx/compose/foundation/foundation-layout/1.13.0/foundation-layout-1.13.0.pom',
  layoutSources: 'https://dl.google.com/dl/android/maven2/androidx/compose/foundation/foundation-layout/1.13.0/foundation-layout-1.13.0-sources.jar',
  layoutAndroidAar: 'https://dl.google.com/dl/android/maven2/androidx/compose/foundation/foundation-layout-android/1.13.0/foundation-layout-android-1.13.0.aar',
  aarMetadata: 'META-INF/com/android/build/gradle/aar-metadata.properties',
  api: 'https://developer.android.com/reference/kotlin/androidx/compose/foundation/layout/GridScope',
  release: 'https://developer.android.com/jetpack/androidx/releases/compose-foundation',
  bomMapping: 'https://developer.android.com/develop/ui/compose/bom/bom-mapping',
  novemberRelease: 'https://developer.android.com/blog/posts/jetpack-compose-november-2026-release',
  agp: 'https://developer.android.com/build/releases/agp-9-1-0-release-notes',
  scm: 'https://cs.android.com/androidx/platform/frameworks/support',
  declaration: 'androidx.compose.foundation.layout.Grid',
  gridItem: 'GridScope.Modifier.gridItem(row, column, rowSpan, columnSpan, alignment)',
  experimentalInSource: false,
};

function differ(left, right) {
  const keys = new Set([...Object.keys(left), ...Object.keys(right)]);
  return [...keys].filter((key) => JSON.stringify(left[key]) !== JSON.stringify(right[key]));
}

function lower(values, line, mapping = registry) {
  const sourceDeclaration = structuredClone(values);
  const fact = mapping.extract({
    platform: 'compose',
    operation: 'Grid',
    values,
    location: { file, line, id: 'layout.grid' },
  });
  if (fact.meaning !== 'layout.grid') {
    throw new Error(`Grid did not extract layout.grid: ${JSON.stringify(fact.diagnostics)}`);
  }
  const plan = mapping.lower(fact, 'view');
  if (plan.operation !== 'grid-layout') {
    throw new Error(`view operation ${plan.operation}`);
  }
  return { sourceDeclaration, fact, plan };
}

export function buildPlan() {
  const authoredValues = { tracks: 2, items: ['span', 'b', 'c'], spans: { span: 2 } };
  const negativeValues = { tracks: 2, items: ['span', 'b', 'c'], spans: { span: 1 } };
  const unseenValues = { tracks: 2, items: ['span', 'b', 'c'], spans: { c: 2 } };
  const rowValues = { tracks: 2, items: ['span', 'b', 'c'], spans: { span: 2 }, rowSpan: { span: 2 } };
  const authored = lower(authoredValues, 77);
  const negative = lower(negativeValues, 78);
  const unseen = lower(unseenValues, 79);
  const row = lower(rowValues, 80);
  const authoredFields = authored.plan.fields;
  const negativeFields = negative.plan.fields;
  const unseenFields = unseen.plan.fields;
  const rowFields = row.plan.fields;
  if (differ(authoredFields, negativeFields).join(',') !== 'spans') throw new Error('negative changed more than spans');
  if (differ(authoredFields, unseenFields).join(',') !== 'spans') throw new Error('unseen changed more than spans');
  if (JSON.stringify(negativeFields) === JSON.stringify(unseenFields)) throw new Error('unseen repeats the negative');
  if (differ(authoredFields, rowFields).length !== 0) throw new Error('rowSpan leaked into the lowered view fields');
  const rowDiagnostic = (row.fact.diagnostics || []).find((item) => item.code === 'platform-specific-field' && item.field === 'rowSpan');
  if (!rowDiagnostic) throw new Error('rowSpan was accepted as a neutral field');
  const arms = [
    { name: 'authored', compose: authored, view: authored, unseen: false },
    { name: 'negative', compose: negative, view: negative, unseen: false },
    { name: 'unseen', compose: unseen, view: unseen, unseen: true },
    { name: 'candidate', compose: authored, view: negative, unseen: false },
    { name: 'rowSpan', compose: row, view: authored, unseen: false },
  ];
  // A single occupied column leaves a free track for the following siblings.
  const spanningSibling = lower({ ...negativeValues, rowSpan: { span: 2 } }, 103);
  for (const [span, declaration] of [[1, negative], [2, spanningSibling]]) {
    for (const height of [1, 2]) {
      arms.push({
        name: `row${span}-height${height}`, compose: declaration, view: declaration,
        itemHeightCells: { span: height }, unseen: false,
      });
    }
  }
  // Only the experimental Compose → View route opts into the additional field.
  const grid = rules.find(rule => rule.id === 'layout.grid');
  const rowSpanRegistry = compile([{
    ...grid, fields: [...grid.fields, 'rowSpan'],
    platforms: { compose: grid.platforms.compose, view: grid.platforms.view },
  }]);
  const repaired = lower(spanningSibling.sourceDeclaration, spanningSibling.fact.source.location.line, rowSpanRegistry);
  for (const height of [1, 2]) {
    arms.push({
      name: `row2-height${height}-repair`, compose: spanningSibling, view: repaired,
      itemHeightCells: { span: height }, unseen: false,
    });
  }
  for (const [name, declaration] of [['column1-fixed', negative], ['column2-fixed', authored]]) {
    arms.push({
      name, compose: declaration, view: declaration, unseen: false,
      itemWidthCells: { span: 1, b: 1, c: 1 },
    });
  }
  return {
    directory: 'experiments/style-wrapper-round2/android-grid-source',
    registry: 'experiments/platform-style-rules/registry.mjs',
    meaning: 'layout.grid',
    sourceOperation: 'Grid',
    viewOperation: 'grid-layout',
    pins,
    sources,
    viewports: [
      { width: 390, height: 844 },
      { width: 1440, height: 920 },
    ],
    visuals,
    arms: arms.map((arm) => ({
      name: arm.name,
      unseen: arm.unseen,
      itemHeightCells: arm.itemHeightCells ?? {},
      itemWidthCells: arm.itemWidthCells ?? {},
      composeFields: structuredClone(arm.compose.sourceDeclaration),
      viewFields: structuredClone(arm.view.plan.fields),
      composeResidual: arm.compose.fact.source.residual,
      composeDiagnostics: arm.compose.fact.diagnostics,
      viewDiagnostics: arm.view.plan.diagnostics,
      changed: differ(arm.compose.sourceDeclaration, arm.view.plan.fields),
    })),
    controls: {
      lazyVerticalGrid: 'not a reference and not drawn',
      candidateOnly: 'candidate keeps the authored Compose fields and gives the View the negative spans',
      rowSpanRepair: 're-extract the same source through the extended Grid row and forward both spans to View',
      rowSpan: 'rowSpan is on stable gridItem and is rejected by the neutral field list, so the View arm stays on the authored spans',
    },
  };
}

if (process.argv[1] && process.argv[1].endsWith('plan.mjs')) {
  const destination = process.argv[2];
  if (!destination) throw new Error('Usage: node plan.mjs OUT.json');
  const document = buildPlan();
  writeFileSync(destination, `${JSON.stringify(document, null, 2)}\n`);
  console.log(`wrote ${destination} arms=${document.arms.length}`);
}
