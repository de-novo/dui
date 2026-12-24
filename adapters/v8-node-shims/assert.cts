// Leaving with step C: `node:assert`, the checks undici and jsdom make on their own state.
const util: typeof import("./util.cts") = require("./util.cts");

class AssertionError extends Error {
  readonly code = "ERR_ASSERTION";
  readonly actual: unknown;
  readonly expected: unknown;
  readonly operator: string;
  constructor(options: {
    message?: string;
    actual?: unknown;
    expected?: unknown;
    operator?: string;
  }) {
    super(
      options.message ??
        `${util.inspect(options.actual)} ${options.operator ?? "=="} ${util.inspect(options.expected)}`,
    );
    this.name = "AssertionError";
    this.actual = options.actual;
    this.expected = options.expected;
    this.operator = options.operator ?? "==";
  }
}

function fail(message: unknown, actual?: unknown, expected?: unknown, operator?: string): never {
  if (message instanceof Error) throw message;
  throw new AssertionError({
    message: message === undefined ? undefined : String(message),
    actual,
    expected,
    operator,
  });
}

function ok(value: unknown, message?: unknown): asserts value {
  if (!value) fail(message ?? "The expression evaluated to a falsy value", value, true, "==");
}

const assert = Object.assign(ok, {
  ok,
  fail: (message?: unknown) => fail(message ?? "Failed"),
  AssertionError,
  equal: (actual: unknown, expected: unknown, message?: unknown) =>
    actual == expected ? undefined : fail(message, actual, expected, "=="),
  notEqual: (actual: unknown, expected: unknown, message?: unknown) =>
    actual != expected ? undefined : fail(message, actual, expected, "!="),
  strictEqual: (actual: unknown, expected: unknown, message?: unknown) =>
    Object.is(actual, expected) ? undefined : fail(message, actual, expected, "strictEqual"),
  notStrictEqual: (actual: unknown, expected: unknown, message?: unknown) =>
    !Object.is(actual, expected) ? undefined : fail(message, actual, expected, "notStrictEqual"),
  deepStrictEqual: (actual: unknown, expected: unknown, message?: unknown) =>
    util.isDeepStrictEqual(actual, expected)
      ? undefined
      : fail(message, actual, expected, "deepStrictEqual"),
});
Object.assign(assert, { strict: assert });

export = assert;
