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
import { memorySample } from "./semantic/memory.mts";
import { ProjectSession, type Refresh } from "./semantic/project.mts";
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
  memorySample: memorySample(),
});

function health() {
  return {
    ok: !unavailable,
    compiler: version ?? null,
    capabilities,
    compilerProvenance: compilerEvidence,
    memorySample: memorySample(true),
  };
}

function closeSession() {
  try {
    session?.close();
  } catch {}
}

type Request = Refresh &
  (
    | { op: "health" }
    | { op: "query"; queries: import("./semantic/queries.mts").Batch[] }
    | { op: "inspectFiles"; files: import("./semantic/inspect.mts").FileProbe[] }
    | { op: "inspectProgramFiles" }
  );

function answer(request: Request) {
  if (request.op === "health") return { status: "ok", health: health() };
  if (!["inspectFiles", "inspectProgramFiles", "query"].includes(request.op))
    return { status: "error", reason: "unknown operation" };
  if (!session) throw Error(unavailable ?? "compiler service unavailable");
  const result =
    request.op === "query"
      ? { inputTypes: queryTypes(session, request), diagnostics: [] }
      : {
          files:
            request.op === "inspectFiles"
              ? inspectFiles(session, request)
              : inspectProgramFiles(session, request),
        };
  return {
    status: "ok",
    compiler: version,
    compilerProvenance: compilerEvidence,
    ...result,
    memorySample: memorySample(),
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
    send({ id, status: "error", reason: String(error), memorySample: memorySample() });
  }
});
lines.on("close", closeSession);
