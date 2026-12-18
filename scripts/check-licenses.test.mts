import assert from "node:assert/strict";
import test from "node:test";
import { parseSpdx, satisfies } from "./check-licenses.mts";

const allowed = (id: string) => ["MIT", "Apache-2.0", "Unicode-3.0"].includes(id);
const ok = (text: string) => satisfies(parseSpdx(text), allowed);

test("OR needs one allowed side, AND needs both", () => {
  assert.equal(ok("MIT OR GPL-3.0"), true);
  assert.equal(ok("MIT AND GPL-3.0"), false);
  assert.equal(ok("(MIT OR Apache-2.0) AND Unicode-3.0"), true);
  assert.equal(ok("(MIT OR GPL-3.0) AND MPL-2.0"), false);
});

test("AND binds tighter than OR", () => {
  assert.equal(ok("GPL-3.0 OR MIT AND Apache-2.0"), true);
  assert.equal(ok("MIT AND GPL-3.0 OR MPL-2.0"), false);
});

test("legacy slash is OR and WITH follows its base license", () => {
  assert.equal(ok("MIT/Apache-2.0"), true);
  assert.equal(ok("Apache-2.0 WITH LLVM-exception OR MIT"), true);
  assert.equal(ok("GPL-2.0 WITH Classpath-exception-2.0"), false);
});

test("malformed expressions are rejected, not guessed", () => {
  assert.throws(() => parseSpdx("(MIT OR Apache-2.0"));
  assert.throws(() => parseSpdx("MIT OR"));
  assert.throws(() => parseSpdx("MIT Apache-2.0"));
});
