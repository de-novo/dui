// A small server of a page, and the worker that opens it, for the tests of served pages.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import type { ChildProcess } from "node:child_process";
import {
  existsSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import http from "node:http";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import path from "node:path";
import { createInterface } from "node:readline";
import type { TestContext } from "node:test";
import { fileURLToPath } from "node:url";

export type Fact = {
  follow?: string;
  result?: string;
  events?: number;
  reason?: string;
  url?: string;
  because?: string;
};
export type Server = {
  origin: string;
  asked: string[];
  requests: http.IncomingMessage[];
  send: (data: string) => void;
};

/** Answers `files` (type and text) by path, as they are at that moment, and holds every request for `/events` open as an event stream. */
export async function serve(
  context: TestContext,
  files: Record<string, [string, string]>,
  handle?: (request: http.IncomingMessage, response: http.ServerResponse) => boolean,
): Promise<Server> {
  const asked: string[] = [];
  const requests: http.IncomingMessage[] = [];
  const streams = new Set<http.ServerResponse>();
  const server = http.createServer((request, response) => {
    const url = request.url ?? "/";
    asked.push(url);
    requests.push(request);
    if (handle?.(request, response)) return;
    if (url === "/events") {
      response.writeHead(200, { "content-type": "text/event-stream" });
      response.write(": open\n\n");
      streams.add(response);
      return;
    }
    const file = files[url];
    response.writeHead(file ? 200 : 404, { "content-type": file?.[0] ?? "text/plain" });
    response.end(file?.[1] ?? "missing");
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  context.after(() => {
    server.closeAllConnections();
    server.close();
  });
  const { port } = server.address() as AddressInfo;
  return {
    origin: `http://127.0.0.1:${port}`,
    asked,
    requests,
    send: (data) => {
      for (const stream of streams) stream.write(`data: ${data}\n\n`);
    },
  };
}

/** Runs the worker on the page at `origin`; `next` gives the facts it reports, one by one. */
export function open(
  context: TestContext,
  origin: string,
  follow: boolean,
  state: object = {},
  options: string[] = [],
  /** Runs in the worker before anything else. */
  first = "",
) {
  const root = realpathSync(mkdtempSync(path.join(tmpdir(), "dui-served-test-")));
  writeFileSync(path.join(root, "index.html"), "");
  writeFileSync(path.join(root, "state.json"), JSON.stringify(state));
  const worker = fileURLToPath(new URL("../worker.mjs", import.meta.url));
  const folder = mkdtempSync(path.join(root, "works-in-"));
  const child: ChildProcess = spawn(
    process.execPath,
    [
      "--import",
      `data:text/javascript,${encodeURIComponent(first)}`,
      "--experimental-vm-modules",
      worker,
      "--html",
      path.join(root, "index.html"),
      "--root",
      root,
      "--state-json",
      path.join(root, "state.json"),
      "--out",
      path.join(root, "out.json"),
      "--base-url",
      `${origin}/`,
      "--served",
      ...(follow ? ["--follow"] : []),
      ...options,
    ],
    { cwd: folder, stdio: ["pipe", "pipe", "inherit"] },
  );
  const ended = new Promise((resolve) => child.once("close", resolve));
  context.after(async () => {
    child.kill();
    await ended;
    rmSync(root, { recursive: true, force: true });
  });
  const lines = createInterface({ input: child.stdout! })[Symbol.asyncIterator]();
  /** The next fact, whatever it says. */
  const word = async (): Promise<Fact> => {
    for (;;) {
      const line = await lines.next();
      assert.ok(!line.done, "the worker ended");
      if (line.value.startsWith("{") && line.value.includes('"follow"'))
        return JSON.parse(line.value);
    }
  };
  return {
    ended,
    /** Ends the worker's caller, as far as the worker can see. */
    hangUp: () => child.stdin!.end(),
    result: (file = path.join(root, "out.json")) => JSON.parse(readFileSync(file, "utf8")),
    word,
    /** The addresses that the page has loaded so far. */
    loaded(): string[] {
      const file = path.join(root, "out.json.inputs");
      if (!existsSync(file)) return [];
      const lines = readFileSync(file, "utf8").split("\n").slice(0, -1);
      return lines.map((line) => new URL(JSON.parse(line).url).pathname);
    },
    /** What the page came to: every word but those that it hears the server. */
    async next(): Promise<Fact> {
      for (;;) {
        const fact = await word();
        if (fact.follow !== "queued" && fact.follow !== "heard" && fact.follow !== "listens")
          return fact;
      }
    },
  };
}
