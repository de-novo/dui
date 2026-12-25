import assert from "node:assert/strict";
import test from "node:test";
import { installSystem } from "./operating-system.mts";

const mac = {
  platform: "MacIntel",
  userAgent: "Macintosh; Intel Mac OS X 10_15_7",
  userAgentData: "macOS",
};

test("every answer of a navigator names the same system", async () => {
  const navigator: Record<string, any> = Object.create({
    platform: "",
    userAgent: "Mozilla/5.0 (darwin) AppleWebKit/537.36 (KHTML, like Gecko) engine/1",
  });
  installSystem(navigator, mac);
  assert.equal(navigator.platform, "MacIntel");
  assert.equal(
    navigator.userAgent,
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) engine/1",
  );
  assert.equal(navigator.userAgentData.platform, "macOS");
  assert.deepEqual(await navigator.userAgentData.getHighEntropyValues(["platform"]), {
    brands: [],
    mobile: false,
    platform: "macOS",
  });
});
