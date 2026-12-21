export declare const defaultNow: number;
export declare const defaultSeed: number;
export declare const defaultLocale: string;
export declare const defaultTimezone: string;
export declare const determinismSchemaVersion: number;

export declare const defaultDeterminism: Readonly<{
  schemaVersion: number;
  fixedNow: number;
  seed: number;
  locale: string;
  timezone: string;
}>;

export declare const INTEGER_TYPED_ARRAY_TAGS: Set<string>;

export declare function fixedDate(
  NativeDate: DateConstructor,
  instant?: number | (() => number),
): DateConstructor;

export declare function createSeededPrng(
  seed?: number,
  options?: { onRandom?: () => void },
): {
  nextUint32: () => number;
  random: () => number;
};

export declare function createDeterministicCrypto(
  baseCrypto: Crypto | null | undefined,
  nextUint32: () => number,
  options?: {
    TypeErrorCtor?: typeof TypeError;
    DOMExceptionCtor?: typeof DOMException;
    onRandom?: () => void;
  },
): {
  readonly [Symbol.toStringTag]: string;
  readonly subtle: SubtleCrypto | undefined;
  getRandomValues: <T extends ArrayBufferView>(typedArray: T) => T;
  randomUUID: () => string;
};

export declare function buildChromeDeterminismScript(options?: {
  fixedNow?: number;
  seed?: number;
  locale?: string;
  performanceNow?: number;
}): string;
