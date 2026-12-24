// Leaving with step C: `node:console`. A Console writes to the streams it is given.
import { withAbsent } from "./host.cts";
const util: typeof import("./util.cts") = require("./util.cts");

interface Stream {
  write(text: string): unknown;
}

class Console {
  readonly #out: Stream;
  readonly #error: Stream;
  constructor(out: Stream | { stdout: Stream; stderr?: Stream }, error?: Stream) {
    const streams = "stdout" in out ? out : { stdout: out, stderr: error };
    this.#out = streams.stdout;
    this.#error = streams.stderr ?? streams.stdout;
  }
  log(...args: unknown[]): void {
    this.#out.write(`${util.format(...args)}\n`);
  }
  info(...args: unknown[]): void {
    this.log(...args);
  }
  debug(...args: unknown[]): void {
    this.log(...args);
  }
  warn(...args: unknown[]): void {
    this.#error.write(`${util.format(...args)}\n`);
  }
  error(...args: unknown[]): void {
    this.warn(...args);
  }
  trace(...args: unknown[]): void {
    this.warn(...args);
  }
  dir(value: unknown): void {
    this.log(util.inspect(value));
  }
  table(value: unknown): void {
    this.log(util.inspect(value));
  }
  assert(condition: unknown, ...args: unknown[]): void {
    if (!condition) this.warn("Assertion failed", ...args);
  }
  time(): void {}
  timeEnd(): void {}
  timeLog(): void {}
  count(): void {}
  countReset(): void {}
  group(): void {}
  groupEnd(): void {}
}

const exported = withAbsent("console", { Console });
export = exported;
