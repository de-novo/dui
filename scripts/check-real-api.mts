// Verify optional real API verification mode (#56):
// 1. Start a real loopback HTTP API server requiring an auth header from `DUI_TEST_AUTH_HEADER`.
// 2. Capture in `apiMode: "live"` with `apiBaseUrl`, `apiProxyPrefix: "/api/"`, and `apiHeaderEnv`:
//    - Real API data renders and verifies (`apiProvenance["/api/shelf"] === "live-api"`).
//    - Read-only guard blocks `POST /api/mutate` (`blockedMutations` records it, 0 server mutations).
//    - Secret auth token value NEVER leaks into `report.json`, `manifest.json`, `facts.json`, or `dui.db`.
// 3. Capture in `apiMode: "hybrid"` with one mocked endpoint + one live endpoint and confirm distinct provenance.
// 4. Verify same-origin API provenance (#450) using `fixtures/same-origin-api`:
//    - Document (`/`), static chunks (`/_next/static/chunks/*`), stylesheet, font, image, and favicon
//      are requested by the browser but never labeled `live-api` or included in `liveApiRequests`.
//    - Actual same-origin API requests (`/api/ping`, `/api/status`, `/api/banner`) remain `live-api`
//      (or `mock` in hybrid mode), and `POST /api/mutate` stays `blocked-mutation`.
// 5. Verify response-body SHA-256 and byte-length evidence (#451) across mock, hybrid, and live:
//    - Exact SHA-256 + byte length matches the loopback fixture payload across all three modes.
//    - Unavailable bodies (redirect, 204 No Content, blocked mutation, pending) omit sha256/bytes cleanly.
//    - Raw private response bodies and auth secrets never appear in report/manifest/facts/snapshot/dui.db.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import {
  cpSync,
  existsSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { createServer } from "node:http";
import { createServer as createNetServer, type AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { basename, join, resolve } from "node:path";

const root = resolve(import.meta.dirname, "..");
const template = join(root, "fixtures/toggle");
const sameOriginFixture = join(root, "fixtures/same-origin-api");
const binary = resolve(process.argv[2] ?? join(root, "target/debug/dui"));
const stage = mkdtempSync(join(tmpdir(), "dui-real-api-check-"));
const secretToken = "Bearer dui-ephemeral-secret-998123";
const privateBodySentinel = "dui-private-response-body-sentinel-451";
const exactFixtureBody = '{"marker":"fixture-exact-response","rune":"live-rune"}';
const exactFixtureSha256 = "56ad503573a8c60ce794aaaba3975e63513784c595e1d2b4e796e2294b579d73";

type ApiResponseEvidence = {
  status?: number;
  provenance?: string;
  sha256?: string;
  bytes?: number;
};

function digestBody(body: string | Buffer): { sha256: string; bytes: number } {
  const buf = typeof body === "string" ? Buffer.from(body, "utf8") : body;
  return {
    sha256: createHash("sha256").update(buf).digest("hex"),
    bytes: buf.byteLength,
  };
}

assert.equal(digestBody(exactFixtureBody).sha256, exactFixtureSha256);
assert.equal(digestBody(exactFixtureBody).bytes, 54);

async function pickFreePort(): Promise<number> {
  return await new Promise<number>((resolvePort, reject) => {
    const probe = createNetServer();
    probe.on("error", reject);
    probe.listen(0, "127.0.0.1", () => {
      const port = (probe.address() as AddressInfo).port;
      probe.close((err) => (err ? reject(err) : resolvePort(port)));
    });
  });
}

async function runDui(args: string[], envExtra: Record<string, string>) {
  return await new Promise<{ status: number; body: Record<string, unknown> }>(
    (resolveRes, reject) => {
      const child = spawn(binary, args, {
        env: { ...process.env, ...envExtra },
        stdio: ["ignore", "pipe", "pipe"],
      });
      let stdout = "";
      let stderr = "";
      child.stdout.setEncoding("utf8");
      child.stderr.setEncoding("utf8");
      child.stdout.on("data", (chunk: string) => {
        stdout += chunk;
      });
      child.stderr.on("data", (chunk: string) => {
        stderr += chunk;
      });
      child.on("error", reject);
      child.on("close", (code) => {
        try {
          assert(stdout.trim().length > 0, `empty stdout for ${args.join(" ")}: ${stderr}`);
          resolveRes({ status: code ?? 1, body: JSON.parse(stdout) });
        } catch (err) {
          reject(err);
        }
      });
    },
  );
}

let mutationHits = 0;
let liveShelfHits = 0;
let slowInFlight = 0;
let slowPeak = 0;
const cookiesSeen: string[] = [];
const apiServer = createServer((req, res) => {
  res.setHeader("Access-Control-Allow-Origin", "*");
  res.setHeader("Access-Control-Allow-Headers", "Authorization, Content-Type");
  if (req.method === "OPTIONS") {
    res.statusCode = 204;
    res.end();
    return;
  }
  if (req.url === "/api/mutate" && req.method === "POST") {
    mutationHits += 1;
    res.statusCode = 200;
    res.setHeader("Content-Type", "application/json");
    res.end(JSON.stringify({ mutated: true }));
    return;
  }
  if (req.url === "/api/shelf" && req.method === "GET") {
    if (req.headers.authorization !== secretToken) {
      res.statusCode = 401;
      res.setHeader("Content-Type", "application/json");
      res.end(JSON.stringify({ error: "unauthorized" }));
      return;
    }
    liveShelfHits += 1;
    res.statusCode = 200;
    res.setHeader("Content-Type", "application/json");
    res.end(JSON.stringify({ title: "Live Shelf From Server" }));
    return;
  }
  // Three slow endpoints that need the page's own bearer token (not apiHeaders).
  if (req.url?.startsWith("/api/slow/")) {
    if (req.headers.authorization !== "Bearer page-token") {
      res.statusCode = 401;
      res.end("{}");
      return;
    }
    slowInFlight += 1;
    slowPeak = Math.max(slowPeak, slowInFlight);
    setTimeout(() => {
      slowInFlight -= 1;
      res.setHeader("Content-Type", "application/json");
      res.end(JSON.stringify({ part: req.url!.slice("/api/slow/".length) }));
    }, 1500);
    return;
  }
  if (req.url === "/api/session" && req.method === "GET") {
    res.setHeader("Set-Cookie", "sid=from-api; Path=/");
    res.setHeader("Content-Type", "application/json");
    res.end(JSON.stringify({ ok: true }));
    return;
  }
  if (req.url === "/api/whoami" && req.method === "GET") {
    cookiesSeen.push(req.headers.cookie ?? "");
    res.setHeader("Content-Type", "application/json");
    res.end(JSON.stringify({ cookie: req.headers.cookie ?? "" }));
    return;
  }
  if (req.url === "/api/hang") return; // never answers
  if (req.url === "/api/banner" && req.method === "GET") {
    res.statusCode = 200;
    res.setHeader("Content-Type", "application/json");
    res.end(JSON.stringify({ banner: "Live Banner" }));
    return;
  }
  if (req.url === "/api/live-shelf" && req.method === "GET") {
    res.statusCode = 200;
    res.setHeader("Content-Type", "application/json");
    res.end(exactFixtureBody);
    return;
  }
  if (req.url === "/api/private" && req.method === "GET") {
    res.statusCode = 200;
    res.setHeader("Content-Type", "application/json");
    res.end(JSON.stringify({ ok: true, secret: privateBodySentinel }));
    return;
  }
  if (req.url === "/api/redirect" && req.method === "GET") {
    res.statusCode = 302;
    res.setHeader("Location", "/api/live-shelf");
    res.end("redirecting");
    return;
  }
  if (req.url === "/api/no-content" && req.method === "GET") {
    res.statusCode = 204;
    res.end();
    return;
  }
  res.statusCode = 404;
  res.end();
});

try {
  await new Promise<void>((resolveReady) => apiServer.listen(0, "127.0.0.1", resolveReady));
  const apiPort = (apiServer.address() as AddressInfo).port;
  const apiBaseUrl = `http://127.0.0.1:${apiPort}`;

  const home = join(stage, "home");
  const env = { HOME: home, DUI_TEST_AUTH_HEADER: secretToken, DUI_TEST_API_BASE: apiBaseUrl };
  const appDir = join(stage, "real-api-app");
  cpSync(template, appDir, {
    recursive: true,
    filter: (p) => !["node_modules", "dist"].includes(basename(p)),
  });
  symlinkSync(join(template, "node_modules"), join(appDir, "node_modules"), "dir");

  writeFileSync(
    join(appDir, "main.tsx"),
    [
      'import { useEffect, useState } from "react";',
      'import { createRoot } from "react-dom/client";',
      "",
      "function App() {",
      '  const [title, setTitle] = useState("");',
      '  const [banner, setBanner] = useState("");',
      "  useEffect(() => {",
      '    fetch("/api/shelf")',
      "      .then((r) => r.json())",
      "      .then((d: { title: string }) => setTitle(d.title));",
      '    fetch("/api/banner")',
      "      .then((r) => r.json())",
      "      .then((d: { banner: string }) => setBanner(d.banner));",
      '    fetch("/api/mutate", { method: "POST", body: "{}" }).catch(() => {});',
      "  }, []);",
      "  if (!title || !banner) return <div>Loading...</div>;",
      "  return (",
      '    <main data-testid="live-api-ready">',
      "      <h1>{title}</h1>",
      "      <p>{banner}</p>",
      "    </main>",
      "  );",
      "}",
      "",
      'createRoot(document.getElementById("app")!).render(<App />);',
      "",
    ].join("\n"),
  );

  // 1. Live mode with env-resolved auth header + read-only mutation guard.
  const liveManifest = join(appDir, "dui.live.json");
  writeFileSync(
    liveManifest,
    JSON.stringify(
      {
        tsconfig: "tsconfig.json",
        path: "/",
        widths: [768],
        readySelector: "[data-testid=live-api-ready]",
        apiMode: "live",
        apiBaseUrl: "env:DUI_TEST_API_BASE",
        apiProxyPrefix: "/api/",
        apiHeaderEnv: { Authorization: "DUI_TEST_AUTH_HEADER" },
        mockResponses: { "/api/shelf": { title: "Mocked Shelf Ignored In Live Mode" } },
      },
      null,
      2,
    ),
  );

  const liveRun = await runDui(["run", appDir, liveManifest], env);
  assert(liveRun.body.output, JSON.stringify(liveRun.body));
  assert(liveShelfHits >= 1, "real API server received authenticated GET /api/shelf");
  assert.equal(mutationHits, 0, "read-only guard blocked POST /api/mutate");

  const liveCells = liveRun.body.cells as {
    status: string;
    observation: {
      text: string;
      apiMode: string;
      apiProvenance: Record<string, string>;
      apiResponses?: Record<string, ApiResponseEvidence>;
      blockedMutations: string[];
    };
  }[];
  const liveCell = liveCells[0]!;
  assert.equal(liveCell.status, "verified", JSON.stringify(liveCell));
  assert(
    liveCell.observation.text.includes("Live Shelf From Server"),
    `expected live API text in DOM, got: ${liveCell.observation.text}`,
  );
  assert.equal(liveCell.observation.apiMode, "live");
  assert.equal(liveCell.observation.apiProvenance["/api/shelf"], "live-api");
  assert.equal(liveCell.observation.apiProvenance["/api/mutate"], "blocked-mutation");
  assert(liveCell.observation.blockedMutations.includes("POST /api/mutate"));
  assert.deepEqual(liveCell.observation.apiResponses?.["/api/shelf"], {
    status: 200,
    provenance: "live-api",
    ...digestBody(JSON.stringify({ title: "Live Shelf From Server" })),
  });
  assert.deepEqual(liveCell.observation.apiResponses?.["/api/banner"], {
    status: 200,
    provenance: "live-api",
    ...digestBody(JSON.stringify({ banner: "Live Banner" })),
  });
  assert.deepEqual(liveCell.observation.apiResponses?.["/api/mutate"], {
    provenance: "blocked-mutation",
  });

  // Secret token must NEVER leak into archived files or SQLite database.
  const runDir = liveRun.body.output as string;
  for (const file of ["report.json", "manifest.json", "facts.json", "snapshot.json"]) {
    const p = join(runDir, file);
    if (existsSync(p)) {
      const content = readFileSync(p, "utf8");
      assert(!content.includes(secretToken), `secret leaked into ${file}`);
    }
  }
  const dbBytes = readFileSync(join(home, ".dui", "dui.db"));
  assert(!dbBytes.includes(Buffer.from(secretToken)), "secret leaked into dui.db");

  // 2. Hybrid mode: /api/banner mocked, /api/shelf served from live API.
  const hybridManifest = join(appDir, "dui.hybrid.json");
  writeFileSync(
    hybridManifest,
    JSON.stringify(
      {
        tsconfig: "tsconfig.json",
        path: "/",
        widths: [768],
        readySelector: "[data-testid=live-api-ready]",
        apiMode: "hybrid",
        apiBaseUrl,
        apiProxyPrefix: "/api/",
        apiHeaderEnv: { Authorization: "DUI_TEST_AUTH_HEADER" },
        mockResponses: { "/api/banner": { banner: "Hybrid Mocked Banner" } },
      },
      null,
      2,
    ),
  );
  const hybridRun = await runDui(["run", appDir, hybridManifest], env);
  assert(hybridRun.body.output, JSON.stringify(hybridRun.body));
  const hybridCells = hybridRun.body.cells as typeof liveCells;
  const hybridCell = hybridCells[0]!;
  assert.equal(hybridCell.status, "verified", JSON.stringify(hybridCell));
  assert(hybridCell.observation.text.includes("Live Shelf From Server"));
  assert(hybridCell.observation.text.includes("Hybrid Mocked Banner"));
  assert.equal(hybridCell.observation.apiProvenance["/api/shelf"], "live-api");
  assert.equal(hybridCell.observation.apiProvenance["/api/banner"], "mock");
  assert.deepEqual(hybridCell.observation.apiResponses?.["/api/shelf"], {
    status: 200,
    provenance: "live-api",
    ...digestBody(JSON.stringify({ title: "Live Shelf From Server" })),
  });
  assert.deepEqual(hybridCell.observation.apiResponses?.["/api/banner"], {
    status: 200,
    provenance: "mock",
    ...digestBody(JSON.stringify({ banner: "Hybrid Mocked Banner" })),
  });
  assert.deepEqual(hybridCell.observation.apiResponses?.["/api/mutate"], {
    provenance: "blocked-mutation",
  });

  // 3. The proxy does not block capture: three 1.5 s requests run together, carry the page's
  // own Authorization header, a response cookie comes back to the page, and a request that
  // never answers is reported by path instead of stalling the run.
  writeFileSync(
    join(appDir, "main.tsx"),
    [
      'import { useEffect, useState } from "react";',
      'import { createRoot } from "react-dom/client";',
      "",
      "function App() {",
      "  const [parts, setParts] = useState<string[]>([]);",
      '  const [cookie, setCookie] = useState("");',
      "  useEffect(() => {",
      '    const auth = { headers: { Authorization: "Bearer page-token" } };',
      '    Promise.all(["a", "b", "c"].map((p) => fetch("/api/slow/" + p, auth).then((r) => r.json())))',
      "      .then((all: { part: string }[]) => setParts(all.map((x) => x.part)));",
      '    fetch("/api/session")',
      '      .then(() => fetch("/api/whoami"))',
      "      .then((r) => r.json())",
      '      .then((d: { cookie: string }) => setCookie(d.cookie || "none"));',
      '    fetch("/api/hang").catch(() => {});',
      "  }, []);",
      "  if (parts.length < 3 || !cookie) return <div>Loading...</div>;",
      "  return (",
      '    <main data-testid="live-api-ready">',
      '      <h1>{parts.join(",")}</h1>',
      "      <p>{cookie}</p>",
      "    </main>",
      "  );",
      "}",
      "",
      'createRoot(document.getElementById("app")!).render(<App />);',
      "",
    ].join("\n"),
  );
  const slowManifest = join(appDir, "dui.slow.json");
  writeFileSync(
    slowManifest,
    JSON.stringify({
      tsconfig: "tsconfig.json",
      path: "/",
      widths: [768],
      readySelector: "[data-testid=live-api-ready]",
      apiMode: "live",
      apiBaseUrl,
      apiProxyPrefix: "/api/",
    }),
  );
  const slowStarted = Date.now();
  const slowRun = await runDui(["run", appDir, slowManifest], env);
  const slowMs = Date.now() - slowStarted;
  const slowCell = (
    slowRun.body.cells as {
      status: string;
      reason: string | null;
      observation: {
        text: string;
        apiPending?: string[];
        apiErrors?: Record<string, number>;
        apiResponses?: Record<string, ApiResponseEvidence>;
      };
    }[]
  )[0]!;
  assert.equal(slowCell.status, "verified", JSON.stringify(slowCell.reason));
  assert.match(slowCell.observation.text, /a,b,c/);
  assert.ok(slowPeak >= 3, `the three slow requests were in flight together (peak ${slowPeak})`);
  assert.deepEqual(slowCell.observation.apiErrors ?? {}, {}, "the page token reached the API");
  assert.deepEqual(slowCell.observation.apiPending, ["/api/hang"]);
  assert.deepEqual(slowCell.observation.apiResponses?.["/api/hang"], {
    provenance: "live-api",
  });
  assert.ok(slowMs < 15000, `capture did not wait on the hanging request (${slowMs} ms)`);

  // 4. Same-origin API provenance regression (#450) against `fixtures/same-origin-api`.
  const sameOriginDir = join(stage, "same-origin-api");
  cpSync(sameOriginFixture, sameOriginDir, { recursive: true });
  const sameOriginPort = await pickFreePort();
  const sameOriginUrl = `http://127.0.0.1:${sameOriginPort}`;
  const staticPaths = [
    "/",
    "/_next/static/chunks/app.js",
    "/_next/static/chunks/extra.js",
    "/_next/static/css/app.css",
    "/fonts/app.woff2",
    "/images/badge.svg",
    "/favicon.ico",
  ];
  type SameOriginCell = {
    status: string;
    observation: {
      text: string;
      apiMode: string;
      apiProvenance: Record<string, string>;
      liveApiRequests: string[];
      blockedMutations: string[];
    };
  };
  type AuditEntry = {
    method: string;
    url: string;
    hasAuth: boolean;
    authMatched: boolean;
  };
  const readAudit = (logPath: string): AuditEntry[] =>
    readFileSync(logPath, "utf8")
      .trim()
      .split("\n")
      .filter(Boolean)
      .map((line) => JSON.parse(line) as AuditEntry);

  // 4a. Same-origin apiBaseUrl without apiProxyPrefix (exact #450 reproduction).
  const auditLive = join(stage, "same-origin-live.audit.jsonl");
  const sameOriginLiveManifest = join(sameOriginDir, "dui.live.json");
  writeFileSync(
    sameOriginLiveManifest,
    JSON.stringify(
      {
        host: "command",
        command: ["node", "server.mjs"],
        port: sameOriginPort,
        env: { DUI_AUDIT_LOG: auditLive },
        path: "/",
        widths: [768],
        readySelector: "[data-testid=same-origin-ready]",
        apiMode: "live",
        apiBaseUrl: sameOriginUrl,
        apiHeaderEnv: { Authorization: "DUI_TEST_AUTH_HEADER" },
      },
      null,
      2,
    ),
  );
  const sameOriginLiveHome = join(stage, "home-same-origin-live");
  const sameOriginLiveRun = await runDui(["run", sameOriginDir, sameOriginLiveManifest], {
    ...env,
    DUI_EXPECTED_AUTH: secretToken,
    HOME: sameOriginLiveHome,
  });
  const sameOriginLiveCell = (sameOriginLiveRun.body.cells as SameOriginCell[])[0]!;
  assert.equal(sameOriginLiveCell.status, "verified", JSON.stringify(sameOriginLiveCell));
  assert(sameOriginLiveCell.observation.text.includes("same-origin-pong"));
  assert(sameOriginLiveCell.observation.text.includes("same-origin-healthy"));
  assert(sameOriginLiveCell.observation.text.includes("Same-Origin Live Banner"));
  assert.deepEqual(sameOriginLiveCell.observation.apiProvenance, {
    "/api/banner": "live-api",
    "/api/mutate": "blocked-mutation",
    "/api/ping": "live-api",
    "/api/status": "live-api",
  });
  assert.deepEqual(sameOriginLiveCell.observation.liveApiRequests, [
    "/api/banner",
    "/api/ping",
    "/api/status",
  ]);
  assert(sameOriginLiveCell.observation.blockedMutations.includes("POST /api/mutate"));
  const liveAuditEntries = readAudit(auditLive);
  const seenStaticUrls = new Set(liveAuditEntries.map((entry) => entry.url));
  for (const staticPath of staticPaths) {
    assert(seenStaticUrls.has(staticPath), `expected browser to request static path ${staticPath}`);
    assert.equal(
      Object.hasOwn(sameOriginLiveCell.observation.apiProvenance, staticPath),
      false,
      `static path ${staticPath} must not appear in apiProvenance`,
    );
    assert(
      !sameOriginLiveCell.observation.liveApiRequests.includes(staticPath),
      `static path ${staticPath} must not appear in liveApiRequests`,
    );
    for (const entry of liveAuditEntries.filter((e) => e.url === staticPath)) {
      assert.equal(entry.hasAuth, false, `static path ${staticPath} must not receive apiHeaderEnv`);
    }
  }
  assert(
    liveAuditEntries.some((entry) => entry.url === "/api/ping" && entry.authMatched),
    "same-origin /api/ping received apiHeaderEnv auth header",
  );
  assert(
    !liveAuditEntries.some((entry) => entry.url === "/api/mutate" && entry.method === "POST"),
    "same-origin POST /api/mutate was blocked before reaching server",
  );
  const sameOriginRunDir = sameOriginLiveRun.body.output as string;
  for (const file of ["report.json", "manifest.json", "facts.json", "snapshot.json"]) {
    const p = join(sameOriginRunDir, file);
    if (existsSync(p)) {
      const content = readFileSync(p, "utf8");
      assert(!content.includes(secretToken), `secret leaked into same-origin ${file}`);
    }
  }
  const sameOriginDbBytes = readFileSync(join(sameOriginLiveHome, ".dui", "dui.db"));
  assert(
    !sameOriginDbBytes.includes(Buffer.from(secretToken)),
    "secret leaked into same-origin dui.db",
  );

  // 4b. Same-origin apiBaseUrl with explicit apiProxyPrefix.
  const sameOriginPrefixPort = await pickFreePort();
  const sameOriginPrefixUrl = `http://127.0.0.1:${sameOriginPrefixPort}`;
  const sameOriginPrefixManifest = join(sameOriginDir, "dui.prefix.json");
  writeFileSync(
    sameOriginPrefixManifest,
    JSON.stringify(
      {
        host: "command",
        command: ["node", "server.mjs"],
        port: sameOriginPrefixPort,
        path: "/",
        widths: [768],
        readySelector: "[data-testid=same-origin-ready]",
        apiMode: "live",
        apiBaseUrl: sameOriginPrefixUrl,
        apiProxyPrefix: "/api/",
        apiHeaderEnv: { Authorization: "DUI_TEST_AUTH_HEADER" },
      },
      null,
      2,
    ),
  );
  const sameOriginPrefixRun = await runDui(["run", sameOriginDir, sameOriginPrefixManifest], {
    ...env,
    DUI_EXPECTED_AUTH: secretToken,
    HOME: join(stage, "home-same-origin-prefix"),
  });
  const sameOriginPrefixCell = (sameOriginPrefixRun.body.cells as SameOriginCell[])[0]!;
  assert.equal(sameOriginPrefixCell.status, "verified", JSON.stringify(sameOriginPrefixCell));
  assert.deepEqual(sameOriginPrefixCell.observation.apiProvenance, {
    "/api/banner": "live-api",
    "/api/mutate": "blocked-mutation",
    "/api/ping": "live-api",
    "/api/status": "live-api",
  });
  assert.deepEqual(sameOriginPrefixCell.observation.liveApiRequests, [
    "/api/banner",
    "/api/ping",
    "/api/status",
  ]);

  // 4c. Same-origin hybrid mode: mocked /api/banner + live /api/ping & /api/status, no static assets.
  const sameOriginHybridPort = await pickFreePort();
  const sameOriginHybridUrl = `http://127.0.0.1:${sameOriginHybridPort}`;
  const sameOriginHybridManifest = join(sameOriginDir, "dui.hybrid.json");
  writeFileSync(
    sameOriginHybridManifest,
    JSON.stringify(
      {
        host: "command",
        command: ["node", "server.mjs"],
        port: sameOriginHybridPort,
        path: "/",
        widths: [768],
        readySelector: "[data-testid=same-origin-ready]",
        apiMode: "hybrid",
        apiBaseUrl: sameOriginHybridUrl,
        mockResponses: { "/api/banner": { banner: "Same-Origin Hybrid Mock" } },
      },
      null,
      2,
    ),
  );
  const sameOriginHybridRun = await runDui(["run", sameOriginDir, sameOriginHybridManifest], {
    ...env,
    HOME: join(stage, "home-same-origin-hybrid"),
  });
  const sameOriginHybridCell = (sameOriginHybridRun.body.cells as SameOriginCell[])[0]!;
  assert.equal(sameOriginHybridCell.status, "verified", JSON.stringify(sameOriginHybridCell));
  assert(sameOriginHybridCell.observation.text.includes("Same-Origin Hybrid Mock"));
  assert.deepEqual(sameOriginHybridCell.observation.apiProvenance, {
    "/api/banner": "mock",
    "/api/mutate": "blocked-mutation",
    "/api/ping": "live-api",
    "/api/status": "live-api",
  });
  assert.deepEqual(sameOriginHybridCell.observation.liveApiRequests, ["/api/ping", "/api/status"]);

  // 4d. Same-origin live mode without apiBaseUrl: snapshot font/image fetches still stay non-API.
  const sameOriginNoBasePort = await pickFreePort();
  const sameOriginNoBaseManifest = join(sameOriginDir, "dui.nobase.json");
  writeFileSync(
    sameOriginNoBaseManifest,
    JSON.stringify(
      {
        host: "command",
        command: ["node", "server.mjs"],
        port: sameOriginNoBasePort,
        path: "/",
        widths: [768],
        readySelector: "[data-testid=same-origin-ready]",
        apiMode: "live",
      },
      null,
      2,
    ),
  );
  const sameOriginNoBaseRun = await runDui(["run", sameOriginDir, sameOriginNoBaseManifest], {
    ...env,
    HOME: join(stage, "home-same-origin-nobase"),
  });
  const sameOriginNoBaseCell = (sameOriginNoBaseRun.body.cells as SameOriginCell[])[0]!;
  assert.equal(sameOriginNoBaseCell.status, "verified", JSON.stringify(sameOriginNoBaseCell));
  assert.deepEqual(sameOriginNoBaseCell.observation.apiProvenance, {
    "/api/banner": "live-api",
    "/api/mutate": "blocked-mutation",
    "/api/ping": "live-api",
    "/api/status": "live-api",
  });
  assert.deepEqual(sameOriginNoBaseCell.observation.liveApiRequests, [
    "/api/banner",
    "/api/ping",
    "/api/status",
  ]);

  // 5. Response-body SHA-256 and byte-length regression (#451) across mock, hybrid, and live.
  writeFileSync(
    join(appDir, "main.tsx"),
    [
      'import { useEffect, useState } from "react";',
      'import { createRoot } from "react-dom/client";',
      "",
      "function App() {",
      '  const [marker, setMarker] = useState("");',
      '  const [banner, setBanner] = useState("");',
      "  const [done, setDone] = useState(false);",
      "  useEffect(() => {",
      '    const shelfReq = fetch("/api/live-shelf")',
      "      .then((r) => r.json())",
      "      .then((d: { marker: string }) => setMarker(d.marker));",
      '    const bannerReq = fetch("/api/banner")',
      "      .then((r) => r.json())",
      "      .then((d: { banner: string }) => setBanner(d.banner));",
      "    const extraReqs = Promise.allSettled([",
      '      fetch("/api/private").then((r) => r.json()),',
      '      fetch("/api/redirect"),',
      '      fetch("/api/no-content"),',
      '      fetch("/api/mutate", { method: "POST", body: "{}" }),',
      "    ]);",
      "    Promise.all([shelfReq, bannerReq, extraReqs]).then(() => setDone(true));",
      "  }, []);",
      "  if (!done || !marker || !banner) return <div>Loading...</div>;",
      "  return (",
      '    <main data-testid="hash-evidence-ready">',
      "      <h1>{marker}</h1>",
      "      <p>{banner}</p>",
      "    </main>",
      "  );",
      "}",
      "",
      'createRoot(document.getElementById("app")!).render(<App />);',
      "",
    ].join("\n"),
  );

  // 5a. Mock mode: mocked /api/live-shelf matches exact 54-byte fixture SHA-256.
  const mockHashManifest = join(appDir, "dui.hash-mock.json");
  const mockBannerPayload = { banner: "Mock Mode Banner" };
  writeFileSync(
    mockHashManifest,
    JSON.stringify(
      {
        tsconfig: "tsconfig.json",
        path: "/",
        widths: [768],
        readySelector: "[data-testid=hash-evidence-ready]",
        apiMode: "mock",
        mockResponses: {
          "/api/live-shelf": JSON.parse(exactFixtureBody),
          "/api/banner": mockBannerPayload,
        },
      },
      null,
      2,
    ),
  );
  const mockHashHome = join(stage, "home-hash-mock");
  const mockHashRun = await runDui(["run", appDir, mockHashManifest], {
    ...env,
    HOME: mockHashHome,
  });
  const mockHashCell = (mockHashRun.body.cells as typeof liveCells)[0]!;
  assert.equal(mockHashCell.status, "verified", JSON.stringify(mockHashCell));
  assert.deepEqual(mockHashCell.observation.apiResponses?.["/api/live-shelf"], {
    status: 200,
    provenance: "mock",
    sha256: exactFixtureSha256,
    bytes: 54,
  });
  assert.deepEqual(mockHashCell.observation.apiResponses?.["/api/banner"], {
    status: 200,
    provenance: "mock",
    ...digestBody(JSON.stringify(mockBannerPayload)),
  });

  // 5b. Hybrid mode: mocked /api/banner + live /api/live-shelf both record exact SHA-256 + bytes.
  const hybridHashManifest = join(appDir, "dui.hash-hybrid.json");
  const hybridBannerPayload = { banner: "Hybrid Hash Banner" };
  writeFileSync(
    hybridHashManifest,
    JSON.stringify(
      {
        tsconfig: "tsconfig.json",
        path: "/",
        widths: [768],
        readySelector: "[data-testid=hash-evidence-ready]",
        apiMode: "hybrid",
        apiBaseUrl,
        apiProxyPrefix: "/api/",
        apiHeaderEnv: { Authorization: "DUI_TEST_AUTH_HEADER" },
        mockResponses: { "/api/banner": hybridBannerPayload },
      },
      null,
      2,
    ),
  );
  const hybridHashHome = join(stage, "home-hash-hybrid");
  const hybridHashRun = await runDui(["run", appDir, hybridHashManifest], {
    ...env,
    HOME: hybridHashHome,
  });
  const hybridHashCell = (hybridHashRun.body.cells as typeof liveCells)[0]!;
  assert.equal(hybridHashCell.status, "verified", JSON.stringify(hybridHashCell));
  assert.deepEqual(hybridHashCell.observation.apiResponses?.["/api/live-shelf"], {
    status: 200,
    provenance: "live-api",
    sha256: exactFixtureSha256,
    bytes: 54,
  });
  assert.deepEqual(hybridHashCell.observation.apiResponses?.["/api/banner"], {
    status: 200,
    provenance: "mock",
    ...digestBody(JSON.stringify(hybridBannerPayload)),
  });

  // 5c. Live mode: exact SHA-256 for /api/live-shelf & /api/private; unavailable bodies omit sha256/bytes;
  // private response body and auth secret never leak into evidence files or SQLite.
  const liveHashManifest = join(appDir, "dui.hash-live.json");
  writeFileSync(
    liveHashManifest,
    JSON.stringify(
      {
        tsconfig: "tsconfig.json",
        path: "/",
        widths: [768],
        readySelector: "[data-testid=hash-evidence-ready]",
        apiMode: "live",
        apiBaseUrl,
        apiProxyPrefix: "/api/",
        apiHeaderEnv: { Authorization: "DUI_TEST_AUTH_HEADER" },
      },
      null,
      2,
    ),
  );
  const liveHashHome = join(stage, "home-hash-live");
  const liveHashRun = await runDui(["run", appDir, liveHashManifest], {
    ...env,
    HOME: liveHashHome,
  });
  const liveHashCell = (liveHashRun.body.cells as typeof liveCells)[0]!;
  assert.equal(liveHashCell.status, "verified", JSON.stringify(liveHashCell));
  assert.deepEqual(liveHashCell.observation.apiResponses?.["/api/live-shelf"], {
    status: 200,
    provenance: "live-api",
    sha256: exactFixtureSha256,
    bytes: 54,
  });
  assert.deepEqual(liveHashCell.observation.apiResponses?.["/api/banner"], {
    status: 200,
    provenance: "live-api",
    ...digestBody(JSON.stringify({ banner: "Live Banner" })),
  });
  assert.deepEqual(liveHashCell.observation.apiResponses?.["/api/private"], {
    status: 200,
    provenance: "live-api",
    ...digestBody(JSON.stringify({ ok: true, secret: privateBodySentinel })),
  });
  assert.equal(liveHashCell.observation.apiResponses?.["/api/redirect"]?.provenance, "live-api");
  assert.equal(liveHashCell.observation.apiResponses?.["/api/redirect"]?.sha256, undefined);
  assert.equal(liveHashCell.observation.apiResponses?.["/api/redirect"]?.bytes, undefined);
  assert.deepEqual(liveHashCell.observation.apiResponses?.["/api/no-content"], {
    status: 204,
    provenance: "live-api",
  });
  assert.deepEqual(liveHashCell.observation.apiResponses?.["/api/mutate"], {
    provenance: "blocked-mutation",
  });

  const liveHashRunDir = liveHashRun.body.output as string;
  for (const file of ["report.json", "manifest.json", "facts.json", "snapshot.json"]) {
    const p = join(liveHashRunDir, file);
    if (existsSync(p)) {
      const content = readFileSync(p, "utf8");
      assert(!content.includes(secretToken), `secret leaked into ${file}`);
      assert(
        !content.includes(privateBodySentinel),
        `raw private response body leaked into ${file}`,
      );
    }
  }
  const liveHashDbBytes = readFileSync(join(liveHashHome, ".dui", "dui.db"));
  assert(!liveHashDbBytes.includes(Buffer.from(secretToken)), "secret leaked into dui.db");
  assert(
    !liveHashDbBytes.includes(Buffer.from(privateBodySentinel)),
    "raw private response body leaked into dui.db",
  );

  console.log(
    JSON.stringify({
      ok: true,
      liveShelfHits,
      mutationHits,
      liveProvenance: liveCell.observation.apiProvenance,
      hybridProvenance: hybridCell.observation.apiProvenance,
      sameOriginLiveProvenance: sameOriginLiveCell.observation.apiProvenance,
      sameOriginPrefixProvenance: sameOriginPrefixCell.observation.apiProvenance,
      sameOriginHybridProvenance: sameOriginHybridCell.observation.apiProvenance,
      sameOriginNoBaseProvenance: sameOriginNoBaseCell.observation.apiProvenance,
      responseBodyHashes: {
        mock: mockHashCell.observation.apiResponses?.["/api/live-shelf"],
        hybrid: hybridHashCell.observation.apiResponses?.["/api/live-shelf"],
        live: liveHashCell.observation.apiResponses?.["/api/live-shelf"],
      },
      secretRedacted: true,
      privateBodyNotPersisted: true,
      slowPeak,
      slowMs,
      cookiesSeen,
    }),
  );
} finally {
  apiServer.close();
  rmSync(stage, { recursive: true, force: true });
}
