// Serialize live JS properties as pairs so the Rust test can check SDK case order.
import { readFileSync } from "node:fs";
import { cases } from "./index.mts";

for (const [host, inputs] of Object.entries(cases)) {
  const file = new URL(`../../../rules/controls/measured/${host}-values.v1.json`, import.meta.url);
  const saved = JSON.parse(readFileSync(file, "utf8"));
  console.log(
    JSON.stringify([host, Object.entries(inputs as object), Object.entries(saved.cases)]),
  );
}
