import { inputBytes } from "../adapters/browserless-execute/input-rules.mts";
// The script that gives a Chrome reference page the clock, the randomness and the navigator
// facts of the browserless executor. A page runs the functions below from their source text: they
// use nothing but their arguments, the page, and what `buildChromeDeterminismScript` defines.
import {
  createDeterministicCrypto,
  createSeededPrng,
  defaultLocale,
  defaultNow,
  defaultSeed,
  fillSeededBytes,
  fixedDate,
  formatUuid,
  hardwareConcurrency,
  INTEGER_TYPED_ARRAY_TAGS,
} from "../adapters/browserless-execute/determinism.mts";

/** Defines members on the interface of a page object and on the object itself, where it can. */
function redefine(name: string, instance: object | undefined, members: PropertyDescriptorMap) {
  const prototype = (globalThis as Record<string, any>)[name]?.prototype as object | undefined;
  for (const target of [prototype, instance]) {
    if (!target) continue;
    for (const [member, descriptor] of Object.entries(members)) {
      try {
        Object.defineProperty(target, member, { ...descriptor, configurable: true });
      } catch {}
    }
  }
}

function fixClock(fixedNow: number, performanceNow: number) {
  Object.defineProperty(globalThis, "Date", {
    value: fixedDate(Date, fixedNow),
    configurable: true,
    writable: true,
  });
  if (!globalThis.performance) return;
  redefine("Performance", globalThis.performance, {
    now: { value: () => performanceNow, writable: true },
    timeOrigin: { get: () => fixedNow },
  });
}

function fixRandomness(seed: number) {
  const { nextUint32, random } = createSeededPrng(seed);
  Object.defineProperty(Math, "random", { value: random, configurable: true, writable: true });
  const { getRandomValues, randomUUID } = createDeterministicCrypto(undefined, nextUint32);
  redefine("Crypto", globalThis.crypto, {
    getRandomValues: { value: getRandomValues, writable: true },
    randomUUID: { value: randomUUID, writable: true },
  });
}

function fixNavigator(locale: string, processors: number) {
  if (!globalThis.navigator) return;
  const languages = Object.freeze([locale]);
  redefine("Navigator", globalThis.navigator, {
    language: { get: () => locale },
    languages: { get: () => languages },
    hardwareConcurrency: { get: () => processors },
  });
}

export function buildChromeDeterminismScript({
  fixedNow = defaultNow,
  seed = defaultSeed,
  locale = defaultLocale,
  performanceNow = 0,
}: {
  fixedNow?: number;
  seed?: number;
  locale?: string;
  performanceNow?: number;
} = {}): string {
  const safeNow = Number.isFinite(fixedNow) ? fixedNow : defaultNow;
  const safeSeed = (Number.isFinite(seed) ? seed : defaultSeed) >>> 0;
  const safeLocale = typeof locale === "string" && locale.trim() ? locale.trim() : defaultLocale;
  const safePerformanceNow = Number.isFinite(performanceNow) ? performanceNow : 0;
  const pageFunctions = [
    fixedDate,
    createSeededPrng,
    fillSeededBytes,
    formatUuid,
    createDeterministicCrypto,
    redefine,
    fixClock,
    fixRandomness,
    fixNavigator,
  ];
  return `(() => {
'use strict';
const inputs = new WebAssembly.Instance(new WebAssembly.Module(new Uint8Array(${JSON.stringify([...inputBytes])}))).exports;
const INTEGER_TYPED_ARRAY_TAGS = new Set(${JSON.stringify([...INTEGER_TYPED_ARRAY_TAGS])});
${pageFunctions.map(String).join("\n")}
fixClock(${JSON.stringify(safeNow)}, ${JSON.stringify(safePerformanceNow)});
fixRandomness(${JSON.stringify(safeSeed)});
fixNavigator(${JSON.stringify(safeLocale)}, ${hardwareConcurrency});
})();`;
}
