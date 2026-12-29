// The first publication has its own exact counts. Execute its unmodified
// audit with the inputs it actually published, then check the entire delta.
import { checkInsets, insetPin } from "./after-insets.mts";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";

const pin = "440c5c082a897726f3939678f0b8b7c77e5a1689";
const base = "45972090b38e49ba2fac0a9571fc28e776f18c67";
const evidence = ".github/pr-evidence";
const compose = evidence + "/compose-style-controls";
const android = evidence + "/android-lengths";
const audit = compose + "/registration/check.mjs";
const ledger = "adapters/render-gpui/fixtures/platform-verdicts.json";
const column = "rules/render/gpui.json";
const matrix = "rules/support-matrix.v1.json";
const git = (...args: string[]) => execFileSync("git", args, { maxBuffer: 32 * 1024 * 1024 });
const prior = (path: string, rev = pin) => JSON.parse(git("show", rev + ":" + path).toString());
const live = (path: string) => JSON.parse(fs.readFileSync(path, "utf8"));

function historical() {
  const cwd = fs.mkdtempSync(join(tmpdir(), "android-registration-"));
  try {
    for (const file of [
      audit,
      ledger,
      column,
      matrix,
      compose + "/results/candidates.json",
      android + "/findings.json",
    ]) {
      const path = join(cwd, file);
      fs.mkdirSync(dirname(path), { recursive: true });
      fs.writeFileSync(path, git("show", pin + ":" + file));
    }
    const dir = git("rev-parse", "--absolute-git-dir").toString().trim();
    execFileSync(process.execPath, [audit], {
      cwd,
      stdio: "inherit",
      env: { ...process.env, GIT_DIR: dir },
    });
  } finally {
    fs.rmSync(cwd, { recursive: true, force: true });
  }
}

function offsets() {
  for (const name of ["scores.json", "direct.json"]) {
    const path = android + "/" + name;
    const offset = (row: { property: string }) => /^initialScrollOffset[XY]$/.test(row.property);
    const before = prior(path).filter(offset);
    assert.equal(before.length, 8);
    assert.deepEqual(live(path).filter(offset), before);
  }
  const paths = git("ls-tree", "-r", "--name-only", pin, "--", android + "/dui")
    .toString()
    .split("\n")
    .filter((p) => p.includes("/scroll_initial_"));
  assert.equal(paths.length, 24);
  for (const path of paths)
    assert.ok(fs.readFileSync(path).equals(git("show", pin + ":" + path)), path);
}

function registration() {
  const before = prior(ledger, base);
  assert.deepEqual(before, prior(ledger, insetPin));
  const findings = prior(android + "/findings.json");
  assert.equal(Object.keys(findings).length, 22);
  const units = ["ch", "ex", "cap", "ic", "lh", "rch", "rex", "rcap", "ric", "rlh"];
  const expected = prior(column, base);
  assert.deepEqual(expected, prior(column, insetPin));
  const template = expected.cells.find(
    (r: { cell: string }) => r.cell === "style.initialScrollOffsetX=length:ch",
  );
  assert.equal(template.status, "supported");
  for (const unit of units) {
    const cell = "style.scrollEdgeEffectLength=length:" + unit;
    const finding = "same picture as the proven layout.fading_edge (light) with 24 dp";
    const key = "android-lengths " + cell;
    assert.ok(!Object.keys(before.cells).some((k) => k.endsWith(" " + cell)), cell);
    before.cells[key] = findings[cell] = finding;
    const i = expected.cells.findIndex((r: { cell: string }) => r.cell === cell);
    assert.equal(expected.cells[i].status, "unsupported");
    assert.equal(expected.cells[i].reason, "no-official-renderer-proof");
    const detail =
      before.hosts["android-lengths"].source +
      ": " +
      finding +
      ", whose picture is equal to the host's";
    expected.cells[i] = { ...template, cell, detail };
  }
  assert.deepEqual(live(android + "/findings.json"), findings);
  assert.deepEqual(live(ledger), before);
  assert.deepEqual(live(column), expected);
}

// The compiled-input audit changes Web attribution without changing which
// style cells are proven. Exclude unresolved placeholders from the denominator.
type Property = {
  renderers: { gpui: { supported: number; total: number } };
  gpuiExamples: { unresolved: number };
};
function coverage(rows: Property[], count: number) {
  let supported = 0,
    total = 0,
    complete = 0;
  for (const row of rows) {
    const gpui = row.renderers.gpui;
    const eligible = gpui.total - row.gpuiExamples.unresolved;
    total += eligible;
    supported += gpui.supported;
    if (gpui.supported === eligible) complete++;
  }
  assert.deepEqual([supported, total, complete], [count, 8359, 370]);
  console.log(supported, "of", total, "style cells,", complete, "complete properties");
}

function support() {
  const expected = prior(matrix, base);
  const web = expected.summary.sourcePlatforms.Web;
  assert.equal(web.linked, 610);
  assert.equal(web.dedicatedProperties, 332);
  assert.deepEqual(
    expected.summary.hostComparisons,
    prior(matrix, insetPin).summary.hostComparisons,
  );
  coverage(expected.modelProperties, 7446);
  const row = expected.modelProperties.find(
    (r: { property: string }) => r.property === "scrollEdgeEffectLength",
  );
  for (const part of [row, expected.summary, expected.summary.sourcePlatforms.Android]) {
    part.gpuiExamples.nativeHost += 10;
    part.gpuiExamples.noOfficialProof -= 10;
  }
  row.renderers.gpui.supported += 10;
  expected.summary.renderers.gpui.supported += 10;
  const testable = expected.summary.gpuiChromeTestable;
  testable.noWebForm -= 10;
  testable.supported += 10;
  testable.total += 10;
  row.hostComparisons.Android.equivalent += 10;
  const hosts = expected.summary.hostComparisons;
  hosts.byPlatform.Android.equivalent += 10;
  hosts.distinctCells.equivalent += 10;
  hosts.raw.equivalent += 10;
  const current = live(matrix);
  assert.deepEqual(current, expected);
  coverage(current.modelProperties, 7456);
}

historical();
checkInsets(prior, column, ledger, matrix);
offsets();
registration();
support();
console.log("10 fade equivalences added, all 22 offsets and unrelated rows preserved");
