// Frozen before capture. Do not edit values to improve a measured score.
// Destination and arguments are the finished neutral-matrix nav-pushed case.
// This file does not read the registry and does not lower a new plan.
// SwiftUI reads authored. UIKit reads plan.fields. Bar, underlap, hosting
// and install are probe conditions, not plan fields.
import { writeFileSync } from 'node:fs';

const rootColor = '#e7e1d6';
const detailColor = '#123a73';
const canvas = '#ffffff';
const argument = { id: 'oak' };

const viewports = [
  { width: 390, height: 844 },
  { width: 1440, height: 920 },
];

function expect(destination, install) {
  if (install === 'initial') {
    return { visible: destination, readings: [destination, destination], install: 'initial-path', pushed: false };
  }
  if (destination === 'detail') {
    return { visible: 'detail', readings: ['root', 'detail'], install: 'push-after-appear', pushed: true };
  }
  return { visible: 'root', readings: ['root'], install: 'no-push', pushed: false };
}

function arm(spec) {
  const sourceDestination = spec.sourceDestination ?? 'detail';
  const planDestination = spec.planDestination ?? 'detail';
  const sourceInstall = spec.sourceInstall ?? 'push';
  const planInstall = spec.planInstall ?? 'push';
  return {
    id: spec.id,
    factor: spec.factor,
    assertion: spec.assertion,
    authored: {
      destination: sourceDestination,
      arguments: argument,
      rootColor,
      detailColor,
      probe: {
        bar: spec.sourceBar ?? 'default',
        underlap: spec.sourceUnderlap ?? 'default',
        install: sourceInstall,
      },
    },
    plan: {
      operation: 'push-controller',
      fields: {
        destination: planDestination,
        arguments: argument,
      },
      probe: {
        bar: spec.planBar ?? 'default',
        underlap: spec.planUnderlap ?? 'default',
        install: planInstall,
        hosted: spec.planHosted ?? false,
      },
    },
    expect: {
      swiftui: expect(sourceDestination, sourceInstall),
      uikit: expect(planDestination, planInstall),
    },
  };
}

const arms = [
  arm({
    id: 'matrix',
    factor: 'baseline',
    assertion: 'Same authored detail, argument oak, and push-controller plan as the neutral matrix. Bars and underlap stay at that probe default.',
  }),
  arm({
    id: 'bar-hide-source',
    factor: 'bar-visibility',
    sourceBar: 'hidden',
    assertion: 'SwiftUI hides the navigation bar. UIKit stays on the matrix probe.',
  }),
  arm({
    id: 'bar-hide-plan',
    factor: 'bar-visibility',
    planBar: 'hidden',
    assertion: 'UIKit hides the navigation bar on the unhosted matrix controller. SwiftUI stays on the matrix probe.',
  }),
  arm({
    id: 'bar-show-source',
    factor: 'bar-inverse',
    sourceBar: 'visible',
    assertion: 'Inverse of hiding the bar: SwiftUI sets the navigation bar explicitly visible. UIKit stays on the matrix probe.',
  }),
  arm({
    id: 'bar-show-plan',
    factor: 'bar-inverse',
    planBar: 'visible',
    assertion: 'Inverse of hiding the bar: UIKit sets the navigation bar explicitly visible on the unhosted controller. SwiftUI stays on the matrix probe.',
  }),
  arm({
    id: 'underlap-source',
    factor: 'underlap',
    sourceUnderlap: 'background',
    assertion: 'SwiftUI paints the destination color in a background that ignores the safe area. UIKit stays on the matrix probe.',
  }),
  arm({
    id: 'underlap-plan',
    factor: 'underlap',
    planUnderlap: 'extend',
    planHosted: true,
    assertion: 'UIKit is in a window, the bar is transparent, and the child extends under it. SwiftUI stays on the matrix probe.',
  }),
  arm({
    id: 'respect-source',
    factor: 'underlap-inverse',
    sourceUnderlap: 'respect',
    assertion: 'Inverse of background underlap: SwiftUI forces an opaque white navigation-bar background and does not ignore the safe area. UIKit stays on the matrix probe.',
  }),
  arm({
    id: 'respect-plan',
    factor: 'underlap-inverse',
    planUnderlap: 'respect',
    planHosted: true,
    assertion: 'Inverse of extending under the bar: UIKit is in a window, the bar is opaque white, and the child does not extend under it. SwiftUI stays on the matrix probe.',
  }),
  arm({
    id: 'hosted-plan',
    factor: 'underlap-host',
    planHosted: true,
    assertion: 'UIKit is in a window with the system bar and edge defaults. This separates hosting from the extend and respect flags. SwiftUI stays on the matrix probe.',
  }),
  arm({
    id: 'source-only-root',
    factor: 'source-destination',
    sourceDestination: 'root',
    assertion: 'Authored destination changes to root. The plan stays detail with argument oak. Bar, underlap, and install stay on the matrix probe.',
  }),
  arm({
    id: 'plan-only-root',
    factor: 'plan-destination',
    planDestination: 'root',
    assertion: 'Plan destination changes to root. Authored destination stays detail with argument oak. Bar, underlap, and install stay on the matrix probe.',
  }),
  arm({
    id: 'initial-path',
    factor: 'install',
    sourceInstall: 'initial',
    planInstall: 'initial',
    assertion: 'Both arms show detail as the initial stack value. Neither arm pushes after appear. Plan fields stay destination detail and argument oak.',
  }),
];

for (const item of arms) {
  const authoredArgs = JSON.stringify(item.authored.arguments);
  const planArgs = JSON.stringify(item.plan.fields.arguments);
  if (authoredArgs !== '{"id":"oak"}' || planArgs !== authoredArgs) {
    throw new Error(`${item.id} changed the frozen argument`);
  }
  if (item.plan.operation !== 'push-controller') {
    throw new Error(`${item.id} changed the lowered operation`);
  }
  if (item.authored.rootColor !== rootColor || item.authored.detailColor !== detailColor) {
    throw new Error(`${item.id} changed a frozen color`);
  }
  if (item.id !== 'source-only-root' && item.authored.destination !== 'detail') {
    throw new Error(`${item.id} changed the authored destination`);
  }
  if (item.id !== 'plan-only-root' && item.plan.fields.destination !== 'detail') {
    throw new Error(`${item.id} changed the plan destination`);
  }
  if (item.id === 'source-only-root' && item.plan.fields.destination !== 'detail') {
    throw new Error('source-only-root also moved the plan');
  }
  if (item.id === 'plan-only-root' && item.authored.destination !== 'detail') {
    throw new Error('plan-only-root also moved the authored destination');
  }
  const probeKeys = Object.keys(item.plan.fields);
  if (probeKeys.join(',') !== 'destination,arguments') {
    throw new Error(`${item.id} added plan fields`);
  }
}

const document = {
  meaning: 'navigation.destination',
  lineage: 'experiments/style-wrapper-round2/ios/frozen-plan.json case nav-pushed',
  fixed: {
    sourceOperation: 'NavigationLink',
    planOperation: 'push-controller',
    arguments: argument,
    rootColor,
    detailColor,
    canvas,
    safeAreaRegions: 'empty',
    mismatch: 'max absolute RGB channel difference greater than 20',
    nonblank: 'any channel below 250',
    settle: { host: 0.2, step: 0.35, after: 0.08 },
    fontSize: 17,
    textPadding: 12,
    marker: { width: 4, height: 4 },
  },
  oracle: 'The band is the union of the rows outside each arm top view-controller frame and each visible navigation-bar frame. Rect edges round outward to whole pixels. A hidden bar adds no rect. A missing top view adds no layout gap. The leading and trailing white runs are reported separately and do not define the band. Cutoffs 20 and 250 stay at the neutral-matrix values.',
  rule: 'A probe factor accounts for the band only when that arm band-only deltaOver20 is within the SwiftUI repeat and the untouched arm keeps the matrix geometry. A destination control accounts for the band only when the band-only count moves with that destination while chrome geometry stays fixed. Remaining pixels are the disagreement outside the band. Record the counts when the factor does not account for the band.',
  viewports,
  region: { x: 0, y: 0, width: 360, height: 300 },
  plate: { x: 0, y: 0, width: 240, height: 180 },
  arms,
};

const output = process.argv[2];
if (!output) {
  process.stderr.write('Usage: plan.mjs OUT.json\n');
  process.exit(1);
}
writeFileSync(output, `${JSON.stringify(document, null, 2)}\n`);
