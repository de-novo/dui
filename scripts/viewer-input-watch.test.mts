import assert from "node:assert/strict";
import test from "node:test";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { observeInputs } from "./viewer-input-watch.mts";

test("input observation catches transient files and restored edits in nested directories", async () => {
  const parent = mkdtempSync(join(tmpdir(), "dui-observe-"));
  const project = join(parent, "app");
  const nested = join(project, "src");
  const file = join(nested, "Orders.tsx");
  try {
    mkdirSync(nested, { recursive: true });
    writeFileSync(file, "original");
    assert.equal(await observeInputs(project, undefined, () => 12), 12);
    await assert.rejects(
      observeInputs(project, undefined, () => {
        const temporary = join(nested, "transient");
        writeFileSync(temporary, "temp");
        rmSync(temporary);
      }),
      /Unexpected filesystem event/,
    );
    await assert.rejects(
      observeInputs(project, undefined, () => {
        writeFileSync(file, "changed");
        writeFileSync(file, "original");
      }),
      /Unexpected filesystem event/,
    );
    await observeInputs(project, file, () => writeFileSync(file, "intended"));
    await assert.rejects(
      observeInputs(project, file, () => {}),
      /Missing intended/,
    );
    await assert.rejects(
      observeInputs(project, file, () => {
        writeFileSync(file, "intended");
        writeFileSync(file + ".bak", "unexpected");
      }),
      /Unexpected filesystem event/,
    );
  } finally {
    rmSync(parent, { recursive: true, force: true });
  }
});
