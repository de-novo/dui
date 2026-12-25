import { appendFileSync } from "node:fs";
import { createServer } from "node:http";

const port = Number(process.env.PORT ?? "4179");
const expectedAuth = process.env.DUI_EXPECTED_AUTH ?? "";
const auditLog = process.env.DUI_AUDIT_LOG ?? "";

function recordAudit(method, url, authHeader) {
  if (!auditLog) return;
  const entry = {
    method,
    url,
    hasAuth: Boolean(authHeader),
    authMatched: Boolean(expectedAuth && authHeader === expectedAuth),
  };
  appendFileSync(auditLog, `${JSON.stringify(entry)}\n`);
}

const server = createServer((req, res) => {
  const method = req.method ?? "GET";
  const url = req.url ?? "/";
  const pathname = url.split("?")[0] ?? "/";
  recordAudit(method, url, req.headers.authorization);

  if (pathname === "/" && method === "GET") {
    res.statusCode = 200;
    res.setHeader("Content-Type", "text/html; charset=utf-8");
    res.end(`<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <title>Same-origin API provenance fixture</title>
    <!-- The headless shell has no tab icon. Request it for the static asset audit. -->
    <link rel="preload" as="image" href="/favicon.ico" />
    <link rel="icon" href="/favicon.ico" />
    <link rel="stylesheet" href="/_next/static/css/app.css" />
  </head>
  <body>
    <img src="/images/badge.svg" alt="Fixture badge" width="24" height="24" />
    <main id="root">Loading...</main>
    <script src="/_next/static/chunks/app.js"></script>
  </body>
</html>
`);
    return;
  }

  if (pathname === "/_next/static/chunks/app.js" && method === "GET") {
    res.statusCode = 200;
    res.setHeader("Content-Type", "application/javascript; charset=utf-8");
    res.end(`(async () => {
  const ping = await fetch("/api/ping").then((r) => r.json());
  const banner = await fetch("/api/banner").then((r) => r.json());
  const status = await new Promise((resolve, reject) => {
    const xhr = new XMLHttpRequest();
    xhr.open("GET", "/api/status");
    xhr.onload = () => resolve(JSON.parse(xhr.responseText));
    xhr.onerror = () => reject(new Error("xhr failed"));
    xhr.send();
  });
  await fetch("/_next/static/chunks/extra.js").then((r) => r.text());
  await fetch("/api/mutate", { method: "POST", body: "{}" }).catch(() => {});
  const root = document.getElementById("root");
  if (root) {
    root.setAttribute("data-testid", "same-origin-ready");
    root.innerHTML =
      "<h1>" + ping.ping + "</h1><p>" + status.status + "</p><p>" + banner.banner + "</p>";
  }
})();
`);
    return;
  }

  if (pathname === "/_next/static/chunks/extra.js" && method === "GET") {
    res.statusCode = 200;
    res.setHeader("Content-Type", "application/javascript; charset=utf-8");
    res.end("export const extraChunk = true;\n");
    return;
  }

  if (pathname === "/_next/static/css/app.css" && method === "GET") {
    res.statusCode = 200;
    res.setHeader("Content-Type", "text/css; charset=utf-8");
    res.end(`@font-face {
  font-family: "FixtureFont";
  src: url("/fonts/app.woff2") format("woff2");
}
body {
  font-family: "FixtureFont", sans-serif;
  margin: 16px;
}
`);
    return;
  }

  if (pathname === "/fonts/app.woff2" && method === "GET") {
    res.statusCode = 200;
    res.setHeader("Content-Type", "font/woff2");
    res.end(Buffer.from("wOF2\x00\x01\x00\x00\x00\x00\x00\x00", "latin1"));
    return;
  }

  if (pathname === "/images/badge.svg" && method === "GET") {
    res.statusCode = 200;
    res.setHeader("Content-Type", "image/svg+xml");
    res.end(
      '<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"><rect width="24" height="24" fill="#2563eb"/></svg>',
    );
    return;
  }

  if (pathname === "/favicon.ico" && method === "GET") {
    res.statusCode = 200;
    res.setHeader("Content-Type", "image/x-icon");
    res.end(Buffer.alloc(16));
    return;
  }

  if (pathname === "/api/ping" && method === "GET") {
    if (expectedAuth && req.headers.authorization !== expectedAuth) {
      res.statusCode = 401;
      res.setHeader("Content-Type", "application/json");
      res.end(JSON.stringify({ error: "unauthorized" }));
      return;
    }
    res.statusCode = 200;
    res.setHeader("Content-Type", "application/json");
    res.end(JSON.stringify({ ok: true, ping: "same-origin-pong" }));
    return;
  }

  if (pathname === "/api/status" && method === "GET") {
    res.statusCode = 200;
    res.setHeader("Content-Type", "application/json");
    res.end(JSON.stringify({ status: "same-origin-healthy" }));
    return;
  }

  if (pathname === "/api/banner" && method === "GET") {
    res.statusCode = 200;
    res.setHeader("Content-Type", "application/json");
    res.end(JSON.stringify({ banner: "Same-Origin Live Banner" }));
    return;
  }

  if (pathname === "/api/mutate" && method === "POST") {
    res.statusCode = 200;
    res.setHeader("Content-Type", "application/json");
    res.end(JSON.stringify({ mutated: true }));
    return;
  }

  res.statusCode = 404;
  res.setHeader("Content-Type", "text/plain; charset=utf-8");
  res.end("not found");
});

server.listen(port, "127.0.0.1");
