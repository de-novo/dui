import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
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
} from "../adapters/browserless-execute/determinism.mjs";
import { captureChromeReference } from "./capture-chrome-reference.mts";
import { buildChromeDeterminismScript } from "./chrome-determinism-script.mts";
import {
  applyChromeDeterminism,
  defaultChromeDeterminism,
  inspectChromeReferenceDeterminism,
  LEGACY_UNSEEDED_REFERENCE_REASON,
  referenceExpandEnvironment,
  resolveChromiumFontMinimums,
} from "./chrome-reference-determinism.mts";
import { findChrome } from "./chromium-page.mts";
import { comparisonProvenance, provenanceSummary } from "./oracle-provenance.mts";

const component = "test#Root";
const build = createHash("sha256").update("<body>fixture</body>").digest("hex");
const provenanceOpts = {
  "model-build-sha256": build,
  "chrome-build-sha256": build,
  "model-width": "800",
  "model-height": "600",
};

function hasChrome(): boolean {
  try {
    findChrome();
    return true;
  } catch {
    return false;
  }
}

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

test(
  "Chrome CDP capture and browserless worker produce identical Date, Math.random, crypto, and Intl outputs",
  { skip: !hasChrome() },
  async () => {
    const stage = mkdtempSync(join(tmpdir(), "dui-chrome-det-"));
    try {
      const htmlPath = join(stage, "index.html");
      const html = `<!doctype html>
<html lang="en">
<head><meta charset="utf-8"><title>Determinism parity</title></head>
<body>
  <main id="app"></main>
  <script>
    const out = document.getElementById('app');
    const now = Date.now();
    const iso = new Date().toISOString();
    const perf = performance.now();
    const randValues = [Math.random(), Math.random(), Math.random(), Math.random(), Math.random()];
    const bytes = Array.from(crypto.getRandomValues(new Uint8Array(8)))
      .map((b) => b.toString(16).padStart(2, '0'))
      .join('');
    const uuid = crypto.randomUUID();
    const dateFmt = new Intl.DateTimeFormat(undefined, {
      year: 'numeric',
      month: '2-digit',
      day: '2-digit',
      hour: '2-digit',
      minute: '2-digit',
      second: '2-digit',
    }).format(new Date());
    const numFmt = new Intl.NumberFormat(undefined, {
      style: 'currency',
      currency: 'USD',
    }).format(1234.56);
    const rowCount = 10 + Math.floor(Math.random() * 15);
    const fields = {
      now: String(now),
      iso,
      perf: String(perf),
      rands: randValues.map((v) => v.toFixed(12)).join(','),
      bytes,
      uuid,
      dateFmt,
      numFmt,
      navLang: navigator.language,
      rowCount: String(rowCount),
    };
    for (const [key, value] of Object.entries(fields)) {
      const p = document.createElement('p');
      p.id = 'field-' + key;
      p.textContent = value;
      out.appendChild(p);
    }
    const ul = document.createElement('ul');
    ul.id = 'rows';
    for (let i = 0; i < rowCount; i += 1) {
      const li = document.createElement('li');
      li.textContent = 'row-' + i + '-' + Math.floor(Math.random() * 1000);
      ul.appendChild(li);
    }
    out.appendChild(ul);
  </script>
</body>
</html>`;
      writeFileSync(htmlPath, html);

      function collectWorkerIds(node: any, map = new Map<string, string>()): Map<string, string> {
        if (!node || typeof node !== "object") return map;
        if (node.kind === "element" && node.attributes?.id) {
          const text = (node.children ?? [])
            .filter((child: any) => child.kind === "text")
            .map((child: any) => child.value ?? child.text ?? "")
            .join("")
            .trim();
          map.set(node.attributes.id, text);
        }
        for (const child of node.children ?? []) collectWorkerIds(child, map);
        return map;
      }

      for (const localeCase of [
        { locale: "en-US", posix: "en_US.UTF-8", uiLanguage: "en-US" },
        { locale: "ko-KR", posix: "ko_KR.UTF-8", uiLanguage: "ko-KR" },
      ]) {
        const stateFile = join(stage, `state-${localeCase.locale}.json`);
        const workerOut = join(stage, `worker-${localeCase.locale}.json`);
        writeFileSync(stateFile, JSON.stringify({ environment: { language: localeCase.locale } }));
        const workerRun = spawnSync(
          process.execPath,
          [
            resolve(import.meta.dirname, "../adapters/browserless-execute/worker.mjs"),
            "--html",
            htmlPath,
            "--root",
            stage,
            "--state-json",
            stateFile,
            "--document-scripts",
            "--out",
            workerOut,
          ],
          {
            env: {
              ...process.env,
              TZ: "UTC",
              LC_ALL: localeCase.posix,
              LANG: localeCase.posix,
            },
            encoding: "utf8",
          },
        );
        assert.equal(workerRun.status, 0, workerRun.stderr + workerRun.stdout);
        const workerJson = JSON.parse(readFileSync(workerOut, "utf8"));
        assert.equal(workerJson.determinism.schemaVersion, determinismSchemaVersion);
        assert.equal(workerJson.determinism.fixedNow, defaultNow);
        assert.equal(workerJson.determinism.seed, defaultSeed);
        assert.equal(workerJson.determinism.locale, localeCase.locale);
        assert.equal(workerJson.determinism.timezone, "UTC");
        assert.ok(workerJson.determinism.clockReads >= 3);
        assert.ok(workerJson.determinism.randomReads >= 8);

        const chromeDump = await captureChromeReference({
          html: htmlPath,
          root: stage,
          width: 800,
          height: 600,
          locale: localeCase.locale,
          timezone: "UTC",
          uiLanguage: localeCase.uiLanguage,
          settleMs: 120,
        });
        assert.equal(chromeDump.determinism.schemaVersion, determinismSchemaVersion);
        assert.equal(chromeDump.determinism.fixedNow, defaultNow);
        assert.equal(chromeDump.determinism.seed, defaultSeed);
        assert.equal(chromeDump.determinism.locale, localeCase.locale);
        assert.equal(chromeDump.determinism.timezone, "UTC");
        assert.equal(chromeDump.determinism.uiLanguage, localeCase.uiLanguage);
        assert.deepEqual(
          chromeDump.determinism.fontMinimums,
          resolveChromiumFontMinimums(process.platform, localeCase.uiLanguage),
        );

        const workerFields = collectWorkerIds(workerJson.tree);
        const chromeFields = new Map<string, string>(
          chromeDump.elements
            .filter((el) => Boolean(el.id))
            .map((el) => [el.id as string, el.text.own]),
        );

        for (const key of [
          "field-now",
          "field-iso",
          "field-perf",
          "field-rands",
          "field-bytes",
          "field-uuid",
          "field-dateFmt",
          "field-numFmt",
          "field-navLang",
          "field-rowCount",
        ]) {
          assert.equal(
            chromeFields.get(key),
            workerFields.get(key),
            `${localeCase.locale} mismatch on ${key}: chrome=${JSON.stringify(chromeFields.get(key))} worker=${JSON.stringify(workerFields.get(key))}`,
          );
        }
        const chromeRowCount = chromeDump.elements.filter((el) => el.tag === "li").length;
        assert.equal(chromeRowCount, Number(workerFields.get("field-rowCount")));
      }
    } finally {
      rmSync(stage, { recursive: true, force: true });
    }
  },
);

test("audit and geometry CLIs exclude clock/random-dependent rows on legacy unseeded references without faking them as passing", () => {
  const stage = mkdtempSync(join(tmpdir(), "dui-legacy-det-"));
  try {
    const rect = { x: 0, y: 0, width: 800, height: 40 };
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
        determinism: {
          schemaVersion: 1,
          fixedNow: defaultNow,
          seed: defaultSeed,
          locale: "en-US",
          timezone: "UTC",
          clockReads: 2,
          randomReads: 5,
        },
      },
      components: [
        {
          id: component,
          root: {
            id: "body",
            kind: "element",
            tag: "body",
            props: {},
            children: [],
            style: [
              { property: "borderRadius", value: { kind: "length", unit: "px", value: 4 } },
              { property: "paddingTop", value: { kind: "length", unit: "px", value: 8 } },
            ],
          },
        },
      ],
    };
    const legacyChrome = {
      url: "https://reference.invalid/orders",
      viewport: { width: 800, height: 600 },
      settle: { settled: true },
      elements: [
        {
          index: 0,
          tag: "body",
          xpath: "/html[1]/body[1]",
          rendered: true,
          text: {},
          rect,
          computed: { borderRadius: "12px", paddingTop: "8px" },
        },
      ],
    };
    const seededChrome = {
      ...legacyChrome,
      determinism: {
        schemaVersion: 1,
        fixedNow: defaultNow,
        seed: defaultSeed,
        locale: "en-US",
        timezone: "UTC",
      },
    };
    writeFileSync(join(stage, "model.json"), JSON.stringify(model));
    writeFileSync(join(stage, "legacy-chrome.json"), JSON.stringify(legacyChrome));
    writeFileSync(join(stage, "seeded-chrome.json"), JSON.stringify(seededChrome));
    writeFileSync(join(stage, "boxes.json"), JSON.stringify([{ ...rect, id: "body", x: 25 }]));

    // 1. Legacy unseeded reference + clock/random execution: audit excludes rows, does not report wrong or fake match.
    const legacyAudit = spawnSync(
      process.execPath,
      [
        join(import.meta.dirname, "audit-chrome-oracle.mts"),
        "--model",
        "model.json",
        "--component",
        component,
        "--chrome",
        "legacy-chrome.json",
        "--out",
        "legacy-audit.json",
        "--fail-on-wrong",
      ],
      { cwd: stage, encoding: "utf8" },
    );
    assert.equal(legacyAudit.status, 0, legacyAudit.stderr + legacyAudit.stdout);
    const legacyAuditReport = JSON.parse(readFileSync(join(stage, "legacy-audit.json"), "utf8"));
    assert.equal(legacyAuditReport.referenceDeterminism.status, "legacy-unseeded");
    assert.equal(legacyAuditReport.referenceDeterminism.legacy, true);
    assert.equal(legacyAuditReport.referenceDeterminism.unseeded, true);
    assert.equal(legacyAuditReport.provenance.determinism.status, "legacy-unseeded");
    assert.equal(legacyAuditReport.counts.wrong, 0);
    assert.equal(legacyAuditReport.counts.match, 0);
    assert.equal(legacyAuditReport.counts.unverifiedLegacyUnseededReference, 2);
    assert.equal(legacyAuditReport.referenceDeterminism.excludedRows, 2);
    assert.deepEqual(
      legacyAuditReport.rows.map((r: any) => [
        r.property,
        r.outcome,
        r.outcomeIfVerified,
        r.exclusion,
      ]),
      [
        ["borderRadius", "unverified", "wrong", "legacy-unseeded-reference"],
        ["paddingTop", "unverified", "match", "legacy-unseeded-reference"],
      ],
    );
    assert.ok(legacyAuditReport.rows[0].reason.includes("clock- and random-dependent"));

    // 2. Seeded reference + same model: mismatch is honestly reported as wrong (exit 1 with --fail-on-wrong).
    const seededAudit = spawnSync(
      process.execPath,
      [
        join(import.meta.dirname, "audit-chrome-oracle.mts"),
        "--model",
        "model.json",
        "--component",
        component,
        "--chrome",
        "seeded-chrome.json",
        "--out",
        "seeded-audit.json",
        "--fail-on-wrong",
      ],
      { cwd: stage, encoding: "utf8" },
    );
    assert.equal(seededAudit.status, 1, seededAudit.stderr + seededAudit.stdout);
    const seededAuditReport = JSON.parse(readFileSync(join(stage, "seeded-audit.json"), "utf8"));
    assert.equal(seededAuditReport.referenceDeterminism.status, "seeded");
    assert.equal(seededAuditReport.referenceDeterminism.legacy, false);
    assert.equal(seededAuditReport.counts.wrong, 1);
    assert.equal(seededAuditReport.counts.match, 1);
    assert.equal(seededAuditReport.counts.unverifiedLegacyUnseededReference, 0);

    // 3. Geometry comparison on legacy unseeded reference excludes clock/random-dependent box explicitly.
    const legacyGeo = spawnSync(
      process.execPath,
      [
        join(import.meta.dirname, "compare-geometry.mts"),
        "--model",
        "model.json",
        "--component",
        component,
        "--chrome",
        "legacy-chrome.json",
        "--boxes",
        "boxes.json",
        "--out",
        "legacy-geo.json",
      ],
      { cwd: stage, encoding: "utf8" },
    );
    assert.equal(legacyGeo.status, 0, legacyGeo.stderr + legacyGeo.stdout);
    const legacyGeoReport = JSON.parse(readFileSync(join(stage, "legacy-geo.json"), "utf8"));
    assert.equal(legacyGeoReport.referenceDeterminism.legacy, true);
    assert.equal(legacyGeoReport.summary.compared, 0);
    assert.equal(legacyGeoReport.summary.unverifiedLegacyUnseededReference, 1);
    assert.equal(legacyGeoReport.rows[0].unverified, LEGACY_UNSEEDED_REFERENCE_REASON);
    assert.equal(legacyGeoReport.rows[0].exclusion, "legacy-unseeded-reference");
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
});

test("per-element clock/random markers exclude only affected rows on legacy references while keeping static siblings scored", () => {
  const stage = mkdtempSync(join(tmpdir(), "dui-legacy-el-"));
  try {
    const bodyRect = { x: 0, y: 0, width: 800, height: 200 };
    const staticRect = { x: 0, y: 0, width: 400, height: 40 };
    const dynamicRect = { x: 0, y: 40, width: 400, height: 40 };
    const model = {
      screens: [{ id: "screen", component, route: "/mixed" }],
      components: [
        {
          id: component,
          root: {
            id: "body",
            kind: "element",
            tag: "body",
            props: {},
            style: [],
            children: [
              {
                id: "static-row",
                kind: "element",
                tag: "div",
                props: { id: { kind: "literal", value: "static-row" } },
                style: [
                  { property: "borderRadius", value: { kind: "length", unit: "px", value: 4 } },
                ],
                children: [],
              },
              {
                id: "clock-row",
                kind: "element",
                tag: "div",
                props: {
                  id: { kind: "literal", value: "clock-row" },
                  "data-dui-determinism": { kind: "literal", value: "clock-dependent" },
                },
                style: [
                  { property: "borderRadius", value: { kind: "length", unit: "px", value: 4 } },
                ],
                children: [],
              },
            ],
          },
        },
      ],
    };
    const legacyChrome = {
      url: "https://reference.invalid/mixed",
      viewport: { width: 800, height: 600 },
      settle: { settled: true },
      elements: [
        {
          index: 0,
          tag: "body",
          xpath: "/html[1]/body[1]",
          rendered: true,
          text: {},
          rect: bodyRect,
          computed: {},
        },
        {
          index: 1,
          tag: "div",
          id: "static-row",
          xpath: "/html[1]/body[1]/div[1]",
          rendered: true,
          text: {},
          rect: staticRect,
          computed: { borderRadius: "4px" },
        },
        {
          index: 2,
          tag: "div",
          id: "clock-row",
          xpath: "/html[1]/body[1]/div[2]",
          rendered: true,
          text: {},
          rect: dynamicRect,
          computed: { borderRadius: "16px" },
        },
      ],
    };
    writeFileSync(join(stage, "model.json"), JSON.stringify(model));
    writeFileSync(join(stage, "chrome.json"), JSON.stringify(legacyChrome));
    writeFileSync(
      join(stage, "boxes.json"),
      JSON.stringify([
        { ...bodyRect, id: "body" },
        { ...staticRect, id: "static-row" },
        { ...dynamicRect, id: "clock-row", x: 50 },
      ]),
    );

    const audit = spawnSync(
      process.execPath,
      [
        join(import.meta.dirname, "audit-chrome-oracle.mts"),
        "--model",
        "model.json",
        "--component",
        component,
        "--chrome",
        "chrome.json",
        "--out",
        "audit.json",
        "--fail-on-wrong",
      ],
      { cwd: stage, encoding: "utf8" },
    );
    assert.equal(audit.status, 0, audit.stderr + audit.stdout);
    const auditReport = JSON.parse(readFileSync(join(stage, "audit.json"), "utf8"));
    assert.equal(auditReport.counts.match, 1);
    assert.equal(auditReport.counts.wrong, 0);
    assert.equal(auditReport.counts.unverifiedLegacyUnseededReference, 1);
    const clockRow = auditReport.rows.find((r: any) => r.nodeId === "clock-row");
    assert.equal(clockRow.outcome, "unverified");
    assert.equal(clockRow.outcomeIfVerified, "wrong");
    assert.ok(clockRow.reason.includes("clock-dependent"));

    const geo = spawnSync(
      process.execPath,
      [
        join(import.meta.dirname, "compare-geometry.mts"),
        "--model",
        "model.json",
        "--component",
        component,
        "--chrome",
        "chrome.json",
        "--boxes",
        "boxes.json",
        "--out",
        "geo.json",
      ],
      { cwd: stage, encoding: "utf8" },
    );
    assert.equal(geo.status, 0, geo.stderr + geo.stdout);
    const geoReport = JSON.parse(readFileSync(join(stage, "geo.json"), "utf8"));
    assert.equal(geoReport.summary.compared, 2);
    assert.equal(geoReport.summary.unverifiedLegacyUnseededReference, 1);
    assert.equal(geoReport.summary.within2px.all.share, 1);
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
});
