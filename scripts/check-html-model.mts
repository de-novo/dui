// The Pages export is a TypeScript module. The Rust `html-model` case owns the inputs and checks.
import assert from "node:assert/strict";
import { exportCapturedModel } from "./build-pages-demo.mts";

const [run, destination, home] = process.argv.slice(2);
assert.ok(run && destination && home, "expected a run, a destination and a home directory");
console.log(JSON.stringify(await exportCapturedModel(run, destination, home)));
