// Leaving with step C: Node's `process`, over the host's arguments, environment, loop and limits.
import { host } from "./host.cts";
const EventEmitter: typeof import("./events.cts") = require("./events.cts");

class Process extends EventEmitter {
  readonly argv = host.argv;
  readonly execArgv: string[] = [];
  readonly argv0 = "dui";
  readonly execPath = host.argv[0];
  readonly env: Record<string, string | undefined> = { ...host.env };
  readonly platform = host.platform;
  readonly arch = host.arch;
  readonly pid = 0;
  readonly ppid = 0;
  readonly title = "dui";
  /** The engine is V8 in dui, not Node; readers that ask for Node's version get an empty one. */
  readonly version = "";
  readonly versions: Record<string, string> = { v8: "15.8.62.23" };
  readonly release = { name: "dui-v8" };
  exitCode: number | undefined = undefined;
  readonly stdout = {
    write: (data: string | Uint8Array) => (host.write(1, data), true),
    isTTY: false,
    fd: 1,
  };
  readonly stderr = {
    write: (data: string | Uint8Array) => (host.write(2, data), true),
    isTTY: false,
    fd: 2,
  };
  readonly stdin = { fd: 0, isTTY: false };
  #cwd = host.cwd;

  cwd(): string {
    return this.#cwd;
  }
  chdir(directory: string): void {
    this.#cwd = directory;
  }
  exit(code?: number): never {
    const exitCode = code ?? this.exitCode ?? 0;
    this.emit("exit", exitCode);
    return host.exit(exitCode);
  }
  nextTick(callback: (...args: unknown[]) => void, ...args: unknown[]): void {
    queueMicrotask(() => callback(...args));
  }
  emitWarning(warning: string | Error): void {
    host.write(
      2,
      `(dui) Warning: ${warning instanceof Error ? warning.message : String(warning)}\n`,
    );
  }
  memoryUsage() {
    const heap = host.heapStatistics();
    return {
      rss: host.resourceUsage()[2],
      heapTotal: heap.total_heap_size,
      heapUsed: heap.used_heap_size,
      external: heap.external_memory,
      arrayBuffers: 0,
    };
  }
  resourceUsage() {
    const [userCPUTime, systemCPUTime, maxRssBytes] = host.resourceUsage();
    return { userCPUTime, systemCPUTime, maxRSS: Math.round(maxRssBytes / 1024) };
  }
  cpuUsage() {
    const [user, system] = host.resourceUsage();
    return { user, system };
  }
  hrtime = Object.assign(
    (previous?: [number, number]) => {
      const nanos = BigInt(Math.round(host.monotonicNow() * 1e6));
      const now: [number, number] = [
        Number(nanos / 1_000_000_000n),
        Number(nanos % 1_000_000_000n),
      ];
      if (!previous) return now;
      const seconds = now[0] - previous[0];
      const rest = now[1] - previous[1];
      return rest < 0 ? [seconds - 1, rest + 1e9] : [seconds, rest];
    },
    { bigint: () => BigInt(Math.round(host.monotonicNow() * 1e6)) },
  );
  uptime(): number {
    return host.monotonicNow() / 1000;
  }
}

const process = new Process();

function report(error: unknown): void {
  const text =
    error instanceof Error ? (error.stack ?? String(error)) : `Uncaught ${String(error)}`;
  host.write(2, `${text}\n`);
}

host.setErrorHandlers(
  (error) => {
    if (process.listenerCount("uncaughtException") > 0) {
      process.emit("uncaughtException", error, "uncaughtException");
      return;
    }
    report(error);
    host.exit(1);
  },
  (reason, promise) => {
    if (process.listenerCount("unhandledRejection") > 0) {
      process.emit("unhandledRejection", reason, promise);
      return;
    }
    report(reason);
    host.exit(1);
  },
);

export = process;
