// Long-lived official-compiler semantic service for schema-v1 slot overlays.
// The service is JSON-lines over stdin/stdout. It never executes project code and
// all type answers come from the project's installed TypeScript 7 compiler.
import { writeSync } from "node:fs";
import readline from "node:readline";
import {
  capabilities,
  compilerEvidence,
  compilerProblem,
  discoveryEvidence,
  root,
  sync,
  version,
} from "./semantic/compiler.mjs";
import { inspectFiles, inspectProgramFiles } from "./semantic/inspect.mts";
import { memoryBytes } from "./semantic/memory.mjs";
import { ProjectSession } from "./semantic/project.mjs";
import { queryTypes } from "./semantic/queries.mts";

const PROTOCOL = 1;

function send(value: unknown) {
  writeSync(1, JSON.stringify(value) + "\n");
}

let session: ProjectSession | null = null;
let unavailable = compilerProblem;
if (!unavailable) {
  try {
    session = new ProjectSession(new sync.API({ cwd: root }));
  } catch (error) {
    unavailable = `compiler service did not start: ${String(error)}`;
  }
}
send({
  status: unavailable ? "unavailable" : "ready",
  protocol: PROTOCOL,
  reason: unavailable ?? undefined,
  compiler: version ?? null,
  capabilities,
  compilerProvenance: compilerEvidence,
  compilerDiscovery: discoveryEvidence,
  memoryBytes: memoryBytes(),
});

function health() {
  return {
    ok: !unavailable,
    compiler: version ?? null,
    capabilities,
    compilerProvenance: compilerEvidence,
    memoryBytes: memoryBytes(true),
  };
}

function closeSession() {
  try {
    session?.close();
  } catch {}
}

type Request = {
  op: string;
  queries: import("./semantic/queries.mts").Batch[];
  files?: { file: string; errorRanges: number[][] }[];
};
const operations: Record<string, (request: Request) => object> = {
  inspectFiles: (request) => ({ files: inspectFiles(session!, request) }),
  inspectProgramFiles: (request) => ({ files: inspectProgramFiles(session!, request) }),
  query: (request) => ({ inputTypes: queryTypes(session!, request), diagnostics: [] }),
};

function answer(request: Request) {
  if (request.op === "health") return { status: "ok", health: health() };
  if (!Object.hasOwn(operations, request.op))
    return { status: "error", reason: "unknown operation" };
  if (unavailable) throw Error(unavailable);
  return {
    status: "ok",
    compiler: version,
    compilerProvenance: compilerEvidence,
    ...operations[request.op](request),
    memoryBytes: memoryBytes(),
  };
}

const lines = readline.createInterface({ input: process.stdin, terminal: false });
lines.on("line", (line) => {
  if (!line.trim()) return;
  let request;
  try {
    request = JSON.parse(line);
  } catch {
    send({ status: "error", reason: "invalid JSON request" });
    return;
  }
  const id = request.id;
  if (request.op === "close") {
    send({ id, status: "ok" });
    closeSession();
    process.exit(0);
  }
  try {
    send({ id, ...answer(request) });
  } catch (error) {
    send({ id, status: "error", reason: String(error), memoryBytes: memoryBytes() });
  }
});
lines.on("close", closeSession);
