import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ChromeCdp } from "./chrome.js";
import {
  styleAnimationSettleTest,
  referenceStyleAnimationTest,
  elementScrollTest,
} from "./unresolved-tests/animation-scroll.js";
import { implicitGridTest, laneGridTest, tableGrowTest } from "./unresolved-tests/grid-table.js";
import {
  overflowWrapTest,
  rootStyleTest,
  simpleStyleTest,
  layeredStyleTest,
  lineSpacingTest,
  nativeColumnsTest,
  heldMotionTest,
  browserStyleTest,
} from "./unresolved-tests/style-props.js";
import { documentHeightTests, executedDocumentTests } from "./unresolved-tests/document.js";
import { positionTests } from "./unresolved-tests/positions.js";
import { unverifiedScreenTests } from "./unresolved-tests/unverified.js";
import { backgroundClipTests, multicolTests } from "./unresolved-tests/box-layout.js";
import {
  labelsPageTests,
  labelDiagnosticTests,
  hiddenLabelTests,
} from "./unresolved-tests/labels.js";
import { canvasTests } from "./unresolved-tests/canvas.js";
import { focusTests, controlTests } from "./unresolved-tests/focus-controls.js";
import { customPropertyTests } from "./unresolved-tests/custom-properties.js";
import {
  rootFontFallbackTests,
  fontFaceTests,
  relativeFontTests,
} from "./unresolved-tests/fonts.js";
import { mediaColorSchemeTests } from "./unresolved-tests/color-scheme.js";
import { imageTests } from "./unresolved-tests/images.js";
import { visibilityTests } from "./unresolved-tests/visibility.js";
import { listMarkerFontTests } from "./unresolved-tests/list-markers.js";

async function main(): Promise<void> {
  const scratch = mkdtempSync(join(tmpdir(), "dui-render-web-unresolved-"));
  const cdp = await ChromeCdp.launch();
  try {
    await referenceStyleAnimationTest(cdp, scratch);
    await elementScrollTest(cdp, scratch);
    await implicitGridTest(cdp, scratch);
    await laneGridTest(cdp, scratch);
    await tableGrowTest(cdp, scratch);
    await overflowWrapTest(cdp, scratch);
    await rootStyleTest(cdp, scratch);
    await simpleStyleTest(cdp, scratch);
    await layeredStyleTest(cdp, scratch);
    await lineSpacingTest(cdp, scratch);
    await nativeColumnsTest(cdp, scratch);
    heldMotionTest(scratch);
    browserStyleTest(scratch);
    await documentHeightTests(cdp, scratch);
    await positionTests(cdp, scratch);
    await unverifiedScreenTests(cdp, scratch);
    await backgroundClipTests(cdp, scratch);
    await multicolTests(cdp, scratch);
    const labelsPageTestsShared = await labelsPageTests(cdp, scratch);
    await canvasTests(cdp, scratch, labelsPageTestsShared);
    await focusTests(cdp, scratch);
    await customPropertyTests(cdp, scratch, labelsPageTestsShared);
    const labelDiagnosticTestsShared = await labelDiagnosticTests(cdp, labelsPageTestsShared);
    await hiddenLabelTests(cdp, scratch, labelsPageTestsShared, labelDiagnosticTestsShared);
    await rootFontFallbackTests(cdp, scratch, labelsPageTestsShared);
    await mediaColorSchemeTests(cdp, scratch);
    await controlTests(cdp, scratch);
    await imageTests(cdp, scratch);
    await fontFaceTests(cdp, scratch);
    await visibilityTests(cdp, scratch);
    await listMarkerFontTests(cdp, scratch);
    await relativeFontTests(cdp, scratch);
    await executedDocumentTests(cdp, scratch);
  } finally {
    await cdp.close();
    rmSync(scratch, { recursive: true, force: true });
  }
  styleAnimationSettleTest();
  console.log(JSON.stringify({ ok: true, test: "unresolved placeholders and canvas background" }));
}

await main();
