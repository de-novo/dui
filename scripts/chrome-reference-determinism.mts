// Shared deterministic environment injection, serialization, validation, and legacy
// unseeded reference handling for Chrome reference captures and oracle comparisons.
import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { buildChromeDeterminismScript } from "./chrome-determinism-script.mts";
import {
  defaultLocale,
  defaultNow,
  defaultSeed,
  defaultTimezone,
  determinismSchemaVersion,
} from "../adapters/browserless-execute/determinism.mjs";
import { literalValue, type Json } from "./oracle-alignment.mts";

export const CHROME_REFERENCE_DETERMINISM_SCHEMA_VERSION = determinismSchemaVersion;
export const LEGACY_UNSEEDED_REFERENCE_REASON = "legacy unseeded reference";

export type FontSizeMinimums = {
  hardPx: number;
  logicalPx: number;
};

export type ChromeReferenceDeterminism = {
  schemaVersion: number;
  fixedNow: number;
  seed: number;
  locale: string;
  timezone: string;
  acceptLanguage?: string;
  uiLanguage?: string;
  fontMinimums?: FontSizeMinimums;
};

export type ModelDeterminismEvidence = {
  schemaVersion: number;
  fixedNow: number;
  seed: number;
  locale: string;
  timezone: string;
  clockReads: number;
  randomReads: number;
};

export type ReferenceDeterminismInspection =
  | {
      status: "seeded";
      legacy: false;
      unseeded: false;
      missing: [];
      determinism: ChromeReferenceDeterminism;
    }
  | {
      status: "legacy-unseeded";
      legacy: true;
      unseeded: true;
      missing: string[];
      determinism: null;
    };

export type DeterminismComparison = {
  status: "matched" | "mismatched" | "legacy-unseeded";
  legacy: boolean;
  unseeded: boolean;
  model: ModelDeterminismEvidence | null;
  chrome: ChromeReferenceDeterminism | null;
  missing: string[];
  conflicts: string[];
};

export type LegacyRowDeterminismExclusion = {
  reason: typeof LEGACY_UNSEEDED_REFERENCE_REASON;
  detail: string;
  clock: boolean;
  random: boolean;
  scope: "element" | "execution" | "diagnostic";
  clockReads?: number;
  randomReads?: number;
};

export type ApplyChromeDeterminismOptions = {
  fixedNow?: number;
  seed?: number;
  locale?: string;
  timezone?: string;
  acceptLanguage?: string;
  uiLanguage?: string;
  fontMinimums?: FontSizeMinimums;
  platform?: string;
  performanceNow?: number;
};

export type CdpCaller = {
  call: (method: string, params?: Record<string, unknown>) => Promise<Record<string, unknown>>;
};

export function defaultChromeDeterminism(): ChromeReferenceDeterminism {
  return {
    schemaVersion: CHROME_REFERENCE_DETERMINISM_SCHEMA_VERSION,
    fixedNow: defaultNow,
    seed: defaultSeed,
    locale: defaultLocale,
    timezone: defaultTimezone,
    acceptLanguage: defaultLocale,
  };
}

let cachedUaBaseline: Json | null = null;

function readChromiumUaBaseline(): Json {
  if (cachedUaBaseline) return cachedUaBaseline;
  const here = dirname(fileURLToPath(import.meta.url));
  const baselinePath = resolve(
    here,
    "../crates/dui-css/rules/browser-chromium-ua-baseline.v1.json",
  );
  cachedUaBaseline = JSON.parse(readFileSync(baselinePath, "utf8")) as Json;
  return cachedUaBaseline;
}

export function normalizeBaselinePlatform(platform: string = process.platform): string {
  if (platform === "darwin" || platform === "macos") return "macos";
  if (platform === "win32" || platform === "windows") return "windows";
  return platform;
}

/**
 * Resolve Chromium's default hard and logical font-size minimums from the versioned
 * UA baseline for one host platform and browser UI language (never document `lang`).
 */
export function resolveChromiumFontMinimums(
  platform: string = process.platform,
  uiLanguage?: string | null,
): FontSizeMinimums | null {
  const baseline = readChromiumUaBaseline();
  const data = baseline?.fontSizeMinimums;
  const platformKey = normalizeBaselinePlatform(platform);
  const platformDefaults = data?.platformDefaults?.[platformKey];
  if (
    !platformDefaults ||
    !Number.isSafeInteger(platformDefaults.hardPx) ||
    platformDefaults.hardPx < 0 ||
    !Number.isSafeInteger(platformDefaults.logicalPx) ||
    platformDefaults.logicalPx < 0
  ) {
    return null;
  }
  let logicalPx: number = platformDefaults.logicalPx;
  const primary = typeof uiLanguage === "string" ? uiLanguage.trim().split(/[-_]/)[0] : "";
  const overrides = data?.uiLanguageLogicalOverridesPx;
  if (primary && overrides && typeof overrides === "object") {
    for (const [languageKey, overridePx] of Object.entries(overrides)) {
      if (
        languageKey.toLowerCase() === primary.toLowerCase() &&
        Number.isSafeInteger(overridePx) &&
        (overridePx as number) >= 0
      ) {
        logicalPx = overridePx as number;
      }
    }
  }
  return { hardPx: platformDefaults.hardPx, logicalPx };
}

function nonEmptyString(value: unknown): string | undefined {
  return typeof value === "string" && value.trim().length > 0 ? value.trim() : undefined;
}

function validFontMinimums(value: unknown): FontSizeMinimums | undefined {
  if (!value || typeof value !== "object" || Array.isArray(value)) return undefined;
  const raw = value as Json;
  if (
    !Number.isSafeInteger(raw.hardPx) ||
    raw.hardPx < 0 ||
    !Number.isSafeInteger(raw.logicalPx) ||
    raw.logicalPx < 0
  ) {
    return undefined;
  }
  return { hardPx: raw.hardPx, logicalPx: raw.logicalPx };
}

export function resolveChromeDeterminismOptions(
  options: ApplyChromeDeterminismOptions = {},
): ChromeReferenceDeterminism {
  const fixedNow =
    typeof options.fixedNow === "number" && Number.isSafeInteger(options.fixedNow)
      ? options.fixedNow
      : defaultNow;
  const seed =
    typeof options.seed === "number" && Number.isFinite(options.seed)
      ? options.seed >>> 0
      : defaultSeed;
  const locale = nonEmptyString(options.locale) ?? defaultLocale;
  const timezone = nonEmptyString(options.timezone) ?? defaultTimezone;
  const acceptLanguage = nonEmptyString(options.acceptLanguage) ?? locale;
  const uiLanguage = nonEmptyString(options.uiLanguage);
  const explicitMinimums = validFontMinimums(options.fontMinimums);
  const fontMinimums =
    explicitMinimums ??
    (uiLanguage
      ? (resolveChromiumFontMinimums(options.platform, uiLanguage) ?? undefined)
      : undefined);
  return {
    schemaVersion: CHROME_REFERENCE_DETERMINISM_SCHEMA_VERSION,
    fixedNow,
    seed,
    locale,
    timezone,
    acceptLanguage,
    ...(uiLanguage ? { uiLanguage } : {}),
    ...(fontMinimums ? { fontMinimums } : {}),
  };
}

/**
 * Inject dui's exact deterministic clock, PRNG/crypto seed, Intl locale, timezone,
 * and Accept-Language header into a Chrome DevTools page BEFORE navigation.
 */
export async function applyChromeDeterminism(
  page: CdpCaller,
  options: ApplyChromeDeterminismOptions = {},
): Promise<ChromeReferenceDeterminism> {
  const determinism = resolveChromeDeterminismOptions(options);
  await page.call("Network.enable");
  await page.call("Network.setExtraHTTPHeaders", {
    headers: { "Accept-Language": determinism.acceptLanguage ?? determinism.locale },
  });
  await page.call("Emulation.setLocaleOverride", { locale: determinism.locale });
  await page.call("Emulation.setTimezoneOverride", { timezoneId: determinism.timezone });
  const source = buildChromeDeterminismScript({
    fixedNow: determinism.fixedNow,
    seed: determinism.seed,
    locale: determinism.locale,
    performanceNow: options.performanceNow ?? 0,
  });
  await page.call("Page.addScriptToEvaluateOnNewDocument", { source });
  return determinism;
}

export function inspectChromeReferenceDeterminism(chrome: Json): ReferenceDeterminismInspection {
  const candidate =
    chrome?.determinism &&
    typeof chrome.determinism === "object" &&
    !Array.isArray(chrome.determinism)
      ? (chrome.determinism as Json)
      : chrome?.capture?.determinism &&
          typeof chrome.capture.determinism === "object" &&
          !Array.isArray(chrome.capture.determinism)
        ? (chrome.capture.determinism as Json)
        : null;
  if (!candidate) {
    return {
      status: "legacy-unseeded",
      legacy: true,
      unseeded: true,
      missing: ["chrome.determinism"],
      determinism: null,
    };
  }
  const missing: string[] = [];
  const schemaVersion =
    Number.isSafeInteger(candidate.schemaVersion) && candidate.schemaVersion >= 1
      ? (candidate.schemaVersion as number)
      : null;
  if (schemaVersion === null) missing.push("chrome.determinism.schemaVersion");
  const fixedNow =
    typeof candidate.fixedNow === "number" && Number.isSafeInteger(candidate.fixedNow)
      ? candidate.fixedNow
      : null;
  if (fixedNow === null) missing.push("chrome.determinism.fixedNow");
  const seed =
    typeof candidate.seed === "number" &&
    Number.isSafeInteger(candidate.seed) &&
    candidate.seed >= 0 &&
    candidate.seed <= 0xffffffff
      ? candidate.seed
      : null;
  if (seed === null) missing.push("chrome.determinism.seed");
  const locale = nonEmptyString(candidate.locale) ?? null;
  if (locale === null) missing.push("chrome.determinism.locale");
  if (
    missing.length > 0 ||
    schemaVersion === null ||
    fixedNow === null ||
    seed === null ||
    locale === null
  ) {
    return {
      status: "legacy-unseeded",
      legacy: true,
      unseeded: true,
      missing,
      determinism: null,
    };
  }
  const timezone = nonEmptyString(candidate.timezone) ?? defaultTimezone;
  const acceptLanguage = nonEmptyString(candidate.acceptLanguage);
  const uiLanguage = nonEmptyString(candidate.uiLanguage);
  const fontMinimums = validFontMinimums(candidate.fontMinimums);
  return {
    status: "seeded",
    legacy: false,
    unseeded: false,
    missing: [],
    determinism: {
      schemaVersion,
      fixedNow,
      seed,
      locale,
      timezone,
      ...(acceptLanguage ? { acceptLanguage } : {}),
      ...(uiLanguage ? { uiLanguage } : {}),
      ...(fontMinimums ? { fontMinimums } : {}),
    },
  };
}

export type ReferenceExpandEnvironment = {
  language: string | null;
  uiLanguage: string | null;
  fontMinimums: FontSizeMinimums | null;
  cliArgs: string[];
  sourceInputsEnvironment: Record<string, unknown>;
};

/**
 * Derive `dui expand` environment inputs from a Chrome reference file's recorded
 * determinism/UI-language profile. Deliberately never reads document `lang` as
 * browser UI language so Chromium's UI-language font minimum matches the reference.
 */
export function referenceExpandEnvironment(
  chrome: Json,
  options: { platform?: string } = {},
): ReferenceExpandEnvironment {
  const inspection = inspectChromeReferenceDeterminism(chrome);
  const determinism = inspection.determinism;
  const uiLanguage =
    determinism?.uiLanguage ??
    nonEmptyString(chrome?.uiLanguage) ??
    nonEmptyString(chrome?.capture?.uiLanguage) ??
    null;
  const language = determinism?.locale ?? nonEmptyString(chrome?.locale) ?? uiLanguage ?? null;
  const fontMinimums =
    determinism?.fontMinimums ??
    validFontMinimums(chrome?.fontMinimums) ??
    validFontMinimums(chrome?.capture?.fontMinimums) ??
    (uiLanguage ? resolveChromiumFontMinimums(options.platform, uiLanguage) : null);
  const cliArgs: string[] = [];
  if (language) {
    cliArgs.push("--language", language);
  }
  const sourceInputsEnvironment: Record<string, unknown> = {};
  if (language) sourceInputsEnvironment.language = language;
  if (fontMinimums) sourceInputsEnvironment.fontMinimums = fontMinimums;
  return {
    language,
    uiLanguage,
    fontMinimums,
    cliArgs,
    sourceInputsEnvironment,
  };
}

export function modelDeterminismEvidence(model: Json): ModelDeterminismEvidence | null {
  const raw = model?.executedDocument?.determinism;
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) return null;
  if (
    !Number.isSafeInteger(raw.schemaVersion) ||
    raw.schemaVersion < 1 ||
    !Number.isSafeInteger(raw.fixedNow) ||
    !Number.isSafeInteger(raw.seed) ||
    raw.seed < 0 ||
    raw.seed > 0xffffffff
  ) {
    return null;
  }
  const locale = nonEmptyString(raw.locale);
  const timezone = nonEmptyString(raw.timezone);
  if (!locale || !timezone) return null;
  const clockReads =
    Number.isSafeInteger(raw.clockReads) && raw.clockReads >= 0 ? (raw.clockReads as number) : 0;
  const randomReads =
    Number.isSafeInteger(raw.randomReads) && raw.randomReads >= 0 ? (raw.randomReads as number) : 0;
  return {
    schemaVersion: raw.schemaVersion,
    fixedNow: raw.fixedNow,
    seed: raw.seed,
    locale,
    timezone,
    clockReads,
    randomReads,
  };
}

export function compareDeterminismInputs(model: Json, chrome: Json): DeterminismComparison {
  const modelEvidence = modelDeterminismEvidence(model);
  const chromeInspection = inspectChromeReferenceDeterminism(chrome);
  const missing: string[] = [...chromeInspection.missing];
  if (model?.executedDocument && !modelEvidence) {
    missing.push("model.determinism");
  }
  if (chromeInspection.legacy) {
    return {
      status: "legacy-unseeded",
      legacy: true,
      unseeded: true,
      model: modelEvidence,
      chrome: null,
      missing,
      conflicts: [],
    };
  }
  const conflicts: string[] = [];
  if (modelEvidence) {
    if (modelEvidence.fixedNow !== chromeInspection.determinism.fixedNow) {
      conflicts.push("fixedNow");
    }
    if (modelEvidence.seed !== chromeInspection.determinism.seed) {
      conflicts.push("seed");
    }
    if (modelEvidence.locale.toLowerCase() !== chromeInspection.determinism.locale.toLowerCase()) {
      conflicts.push("locale");
    }
    if (
      modelEvidence.timezone.toLowerCase() !== chromeInspection.determinism.timezone.toLowerCase()
    ) {
      conflicts.push("timezone");
    }
  }
  return {
    status: conflicts.length > 0 ? "mismatched" : "matched",
    legacy: false,
    unseeded: false,
    model: modelEvidence,
    chrome: chromeInspection.determinism,
    missing,
    conflicts,
  };
}

function dependencyDetail(clock: boolean, random: boolean): string {
  if (clock && random) {
    return `${LEGACY_UNSEEDED_REFERENCE_REASON}: clock- and random-dependent`;
  }
  if (clock) return `${LEGACY_UNSEEDED_REFERENCE_REASON}: clock-dependent`;
  return `${LEGACY_UNSEEDED_REFERENCE_REASON}: random-dependent`;
}

export function elementDeterminismDependency(
  element: Json | null | undefined,
): { clock: boolean; random: boolean } | null {
  let current = element;
  let clock = false;
  let random = false;
  while (current && typeof current === "object") {
    const marker = current.determinism;
    if (marker && typeof marker === "object") {
      if (marker.clockDependent === true) clock = true;
      if (marker.randomDependent === true) random = true;
    }
    const clockProp = literalValue(current.props?.["data-dui-clock-dependent"]);
    if (clockProp === true || clockProp === "true") clock = true;
    const randomProp = literalValue(current.props?.["data-dui-random-dependent"]);
    if (randomProp === true || randomProp === "true") random = true;
    const combinedProp = literalValue(current.props?.["data-dui-determinism"]);
    if (combinedProp === "clock-dependent") clock = true;
    else if (combinedProp === "random-dependent") random = true;
    else if (combinedProp === "clock-and-random-dependent") {
      clock = true;
      random = true;
    }
    current = current.__parent;
  }
  return clock || random ? { clock, random } : null;
}

export function componentHasElementDeterminismMarkers(elements: Json[]): boolean {
  return elements.some((element) => elementDeterminismDependency(element) !== null);
}

export function modelExecutionDeterminismDependency(model: Json): {
  clock: boolean;
  random: boolean;
  scope: "execution" | "diagnostic";
  clockReads?: number;
  randomReads?: number;
} | null {
  const evidence = modelDeterminismEvidence(model);
  if (evidence && (evidence.clockReads > 0 || evidence.randomReads > 0)) {
    return {
      clock: evidence.clockReads > 0,
      random: evidence.randomReads > 0,
      scope: "execution",
      clockReads: evidence.clockReads,
      randomReads: evidence.randomReads,
    };
  }
  let clock = false;
  let random = false;
  for (const diagnostic of model?.diagnostics ?? []) {
    if (diagnostic?.code === "clock-dependent") clock = true;
    else if (diagnostic?.code === "random-dependent") random = true;
    else if (diagnostic?.code === "clock-or-random-dependent") {
      clock = true;
      random = true;
    }
  }
  return clock || random ? { clock, random, scope: "diagnostic" } : null;
}

/**
 * On a legacy/unseeded Chrome reference, identify rows that depend on the clock or
 * randomness so they are explicitly excluded as unverified rather than misreported as
 * `wrong` or silently faked as passing.
 */
export function legacyRowDeterminismExclusion(
  model: Json,
  element: Json | null | undefined,
  referenceInspection: ReferenceDeterminismInspection,
  hasElementLevelMarkers: boolean,
): LegacyRowDeterminismExclusion | null {
  if (!referenceInspection.legacy) return null;
  const elementDep = elementDeterminismDependency(element);
  if (elementDep) {
    return {
      reason: LEGACY_UNSEEDED_REFERENCE_REASON,
      detail: dependencyDetail(elementDep.clock, elementDep.random),
      clock: elementDep.clock,
      random: elementDep.random,
      scope: "element",
    };
  }
  if (hasElementLevelMarkers) return null;
  const executionDep = modelExecutionDeterminismDependency(model);
  if (!executionDep) return null;
  return {
    reason: LEGACY_UNSEEDED_REFERENCE_REASON,
    detail: dependencyDetail(executionDep.clock, executionDep.random),
    clock: executionDep.clock,
    random: executionDep.random,
    scope: executionDep.scope,
    ...(executionDep.clockReads !== undefined ? { clockReads: executionDep.clockReads } : {}),
    ...(executionDep.randomReads !== undefined ? { randomReads: executionDep.randomReads } : {}),
  };
}
