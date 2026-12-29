import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import vm from "node:vm";
import {
  createDeterministicCrypto,
  createSeededPrng,
  defaultLocale,
  defaultNow,
  defaultSeed,
  defaultTimezone,
  determinismSchemaVersion,
  fixedDate,
  hardwareConcurrency,
} from "../adapters/browserless-execute/determinism.mts";
import { buildChromeDeterminismScript } from "./chrome-determinism-script.mts";
import {
  applyChromeDeterminism,
  defaultChromeDeterminism,
  inspectChromeReferenceDeterminism,
  referenceExpandEnvironment,
  resolveChromiumFontMinimums,
} from "./chrome-reference-determinism.mts";
import { comparisonProvenance, provenanceSummary } from "./oracle-provenance.mts";

const component = "test#Root";
const build = createHash("sha256").update("<body>fixture</body>").digest("hex");
const provenanceOpts = {
  "model-build-sha256": build,
  "chrome-build-sha256": build,
  "model-width": "800",
  "model-height": "600",
};

test("shared determinism script matches executor Date, performance, Math.random, crypto, and navigator", () => {
  const defaults = defaultChromeDeterminism();
  assert.equal(defaults.schemaVersion, determinismSchemaVersion);
  assert.equal(defaults.fixedNow, defaultNow);
  assert.equal(defaults.seed, defaultSeed);
  assert.equal(defaults.locale, defaultLocale);
  assert.equal(defaults.timezone, defaultTimezone);

  const customNow = 1700000000000;
  const customSeed = 0x12345678;
  const customLocale = "ko-KR";

  const expectedDate = fixedDate(Date, customNow);
  const expectedPrng = createSeededPrng(customSeed);
  const expectedCrypto = createDeterministicCrypto(globalThis.crypto, expectedPrng.nextUint32);

  const sandbox: Record<string, unknown> = {
    Date,
    Math: Object.create(Math),
    performance: { now: () => 999, timeOrigin: 1234 },
    crypto: {
      getRandomValues: () => {
        throw new Error("unpatched");
      },
      randomUUID: () => {
        throw new Error("unpatched");
      },
    },
    navigator: { language: "fr-FR", languages: ["fr-FR"] },
    TypeError,
    DOMException,
    Uint8Array,
    Int32Array,
    Float32Array,
    ArrayBuffer,
    Object,
    Array,
    Set,
  };
  sandbox.globalThis = sandbox;
  const context = vm.createContext(sandbox);
  vm.runInContext(
    buildChromeDeterminismScript({
      fixedNow: customNow,
      seed: customSeed,
      locale: customLocale,
      performanceNow: 0,
    }),
    context,
  );

  const observed = vm.runInContext(
    `({
      dateNow: Date.now(),
      iso: new Date().toISOString(),
      explicitIso: new Date(1735689600000).toISOString(),
      dateFn: Date(),
      perfNow: performance.now(),
      perfOrigin: performance.timeOrigin,
      randoms: [Math.random(), Math.random(), Math.random(), Math.random()],
      bytes: Array.from(crypto.getRandomValues(new Uint8Array(12))),
      uuid: crypto.randomUUID(),
      language: navigator.language,
      processors: navigator.hardwareConcurrency,
      languages: Array.from(navigator.languages),
    })`,
    context,
  ) as {
    dateNow: number;
    iso: string;
    explicitIso: string;
    dateFn: string;
    perfNow: number;
    perfOrigin: number;
    randoms: number[];
    bytes: number[];
    uuid: string;
    language: string;
    processors: number;
    languages: string[];
  };

  assert.equal(observed.dateNow, expectedDate.now());
  assert.equal(observed.iso, new expectedDate().toISOString());
  assert.equal(observed.explicitIso, new expectedDate(1735689600000).toISOString());
  assert.equal(observed.dateFn, expectedDate());
  assert.equal(observed.perfNow, 0);
  assert.equal(observed.perfOrigin, customNow);
  assert.deepEqual(Array.from(observed.randoms), [
    expectedPrng.random(),
    expectedPrng.random(),
    expectedPrng.random(),
    expectedPrng.random(),
  ]);
  assert.deepEqual(
    Array.from(observed.bytes),
    Array.from(expectedCrypto.getRandomValues(new Uint8Array(12))),
  );
  assert.equal(observed.uuid, expectedCrypto.randomUUID());
  assert.equal(observed.language, customLocale);
  assert.equal(observed.processors, hardwareConcurrency);
  assert.deepEqual(Array.from(observed.languages), [customLocale]);
});

test("applyChromeDeterminism invokes CDP commands in order and serializes metadata", async () => {
  const calls: Array<{ method: string; params: Record<string, unknown> | undefined }> = [];
  const fakePage = {
    async call(method: string, params?: Record<string, unknown>) {
      calls.push({ method, params });
      return {};
    },
  };
  const recorded = await applyChromeDeterminism(fakePage, {
    fixedNow: defaultNow,
    seed: defaultSeed,
    locale: "en-US",
    timezone: "UTC",
    uiLanguage: "ko-KR",
    platform: "macos",
  });
  assert.deepEqual(
    calls.map((c) => c.method),
    [
      "Network.enable",
      "Network.setExtraHTTPHeaders",
      "Emulation.setLocaleOverride",
      "Emulation.setTimezoneOverride",
      "Page.addScriptToEvaluateOnNewDocument",
    ],
  );
  assert.deepEqual(calls[1].params, { headers: { "Accept-Language": "en-US" } });
  assert.deepEqual(calls[2].params, { locale: "en-US" });
  assert.deepEqual(calls[3].params, { timezoneId: "UTC" });
  assert.equal(typeof calls[4].params?.source, "string");
  assert.deepEqual(recorded, {
    schemaVersion: determinismSchemaVersion,
    fixedNow: defaultNow,
    seed: defaultSeed,
    locale: "en-US",
    timezone: "UTC",
    acceptLanguage: "en-US",
    uiLanguage: "ko-KR",
    fontMinimums: { hardPx: 0, logicalPx: 10 },
  });
});

test("referenceExpandEnvironment uses recorded browser UI language or fontMinimums, never document lang", () => {
  // Korean browser UI on macOS gives logicalPx=10 even when document lang is "en".
  const koUiChrome = {
    url: "https://example.invalid/dashboard",
    documentLang: "en",
    determinism: {
      schemaVersion: 1,
      fixedNow: defaultNow,
      seed: defaultSeed,
      locale: "en-US",
      timezone: "UTC",
      uiLanguage: "ko-KR",
    },
  };
  const koEnv = referenceExpandEnvironment(koUiChrome, { platform: "macos" });
  assert.equal(koEnv.uiLanguage, "ko-KR");
  assert.equal(koEnv.language, "en-US");
  assert.deepEqual(koEnv.fontMinimums, { hardPx: 0, logicalPx: 10 });
  assert.deepEqual(koEnv.sourceInputsEnvironment, {
    language: "en-US",
    fontMinimums: { hardPx: 0, logicalPx: 10 },
  });
  assert.deepEqual(koEnv.cliArgs, ["--language", "en-US"]);

  // English browser UI on macOS gives logicalPx=9.
  assert.deepEqual(resolveChromiumFontMinimums("macos", "en-US"), { hardPx: 0, logicalPx: 9 });
  assert.deepEqual(resolveChromiumFontMinimums("macos", "ko"), { hardPx: 0, logicalPx: 10 });
  assert.deepEqual(resolveChromiumFontMinimums("linux", "en-US"), { hardPx: 0, logicalPx: 6 });
  assert.deepEqual(resolveChromiumFontMinimums("linux", "ko-KR"), { hardPx: 0, logicalPx: 10 });

  // Explicit recorded fontMinimums override platform defaults.
  const explicit = referenceExpandEnvironment(
    {
      determinism: {
        schemaVersion: 1,
        fixedNow: defaultNow,
        seed: defaultSeed,
        locale: "en-US",
        timezone: "UTC",
        uiLanguage: "en-US",
        fontMinimums: { hardPx: 2, logicalPx: 12 },
      },
    },
    { platform: "macos" },
  );
  assert.deepEqual(explicit.fontMinimums, { hardPx: 2, logicalPx: 12 });

  // Legacy reference without uiLanguage or fontMinimums must not invent fontMinimums from document lang.
  const legacy = referenceExpandEnvironment({
    url: "https://example.invalid/",
    documentLang: "ko",
  });
  assert.equal(legacy.uiLanguage, null);
  assert.equal(legacy.fontMinimums, null);
});

test("inspectChromeReferenceDeterminism and comparisonProvenance distinguish seeded, mismatched, and legacy references", () => {
  const legacyCheck = inspectChromeReferenceDeterminism({
    url: "https://example.invalid/",
    viewport: { width: 800, height: 600 },
  });
  assert.equal(legacyCheck.status, "legacy-unseeded");
  assert.equal(legacyCheck.legacy, true);
  assert.equal(legacyCheck.unseeded, true);
  assert.deepEqual(legacyCheck.missing, ["chrome.determinism"]);

  const partialCheck = inspectChromeReferenceDeterminism({
    determinism: { schemaVersion: 0, fixedNow: 12.5, locale: "" },
  });
  assert.equal(partialCheck.status, "legacy-unseeded");
  assert.deepEqual(partialCheck.missing, [
    "chrome.determinism.schemaVersion",
    "chrome.determinism.fixedNow",
    "chrome.determinism.seed",
    "chrome.determinism.locale",
  ]);

  const modelDet = {
    schemaVersion: 1,
    fixedNow: defaultNow,
    seed: defaultSeed,
    locale: "en-US",
    timezone: "UTC",
    clockReads: 2,
    randomReads: 4,
  };
  const model = {
    screens: [{ id: "screen", component, route: "/orders" }],
    executedDocument: {
      url: "https://model.invalid/orders",
      time: {
        selection: {
          kind: "settle",
          id: "settle",
          timeMs: 100,
          afterSettleMs: 0,
          provenance: "time:settle",
        },
      },
      determinism: modelDet,
    },
  };
  const baseChrome = {
    url: "https://reference.invalid/orders",
    viewport: { width: 800, height: 600 },
    settle: { settled: true },
  };

  const matched = comparisonProvenance(
    model,
    component,
    {
      ...baseChrome,
      determinism: {
        schemaVersion: 1,
        fixedNow: defaultNow,
        seed: defaultSeed,
        locale: "en-US",
        timezone: "UTC",
      },
    },
    provenanceOpts,
  );
  assert.equal(matched.status, "matched");
  assert.equal(matched.determinism.status, "matched");
  assert.equal(matched.determinism.legacy, false);
  assert.deepEqual(matched.conflicts, []);
  assert.ok(provenanceSummary(matched).includes("determinism matched"));

  const mismatched = comparisonProvenance(
    model,
    component,
    {
      ...baseChrome,
      determinism: {
        schemaVersion: 1,
        fixedNow: defaultNow + 1000,
        seed: 42,
        locale: "ko-KR",
        timezone: "Asia/Seoul",
      },
    },
    provenanceOpts,
  );
  assert.equal(mismatched.status, "inconsistent");
  assert.equal(mismatched.exploratory, true);
  assert.equal(mismatched.determinism.status, "mismatched");
  assert.deepEqual(mismatched.determinism.conflicts, ["fixedNow", "seed", "locale", "timezone"]);
  assert.deepEqual(mismatched.conflicts, [
    "determinism.fixedNow",
    "determinism.seed",
    "determinism.locale",
    "determinism.timezone",
  ]);
  assert.ok(provenanceSummary(mismatched).includes("determinism mismatched"));

  const legacy = comparisonProvenance(model, component, baseChrome, provenanceOpts);
  assert.equal(legacy.determinism.status, "legacy-unseeded");
  assert.equal(legacy.determinism.legacy, true);
  assert.equal(legacy.determinism.unseeded, true);
  assert.ok(provenanceSummary(legacy).includes("reference legacy/unseeded"));
});
