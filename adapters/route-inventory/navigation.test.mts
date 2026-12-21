import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import {
  extractAngularComponentNavigation,
  extractSvelteComponentNavigation,
  type NavigationContext,
  type RedirectEntry,
} from "./navigation.mts";

function makeContext(
  appRoot: string,
  routes: Record<string, string>,
  redirects: RedirectEntry[] = [],
): { ctx: NavigationContext; registered: Array<{ path: string; language: string }> } {
  const registered: Array<{ path: string; language: string }> = [];
  const ctx: NavigationContext = {
    appRoot,
    screenByRoute: new Map(Object.entries(routes)),
    redirectByFrom: new Map(redirects.map((entry) => [entry.from, entry])),
    registerFile(path, language) {
      registered.push({ path, language });
      return path;
    },
    readText(path) {
      return readFileSync(join(appRoot, path), "utf8");
    },
  };
  return { ctx, registered };
}

test("SvelteKit extracts provable literal links and keeps dynamic and script navigation unresolved", () => {
  const dir = mkdtempSync(join(tmpdir(), "dui-svelte-nav-"));
  try {
    mkdirSync(join(dir, "src/routes"), { recursive: true });
    const source = [
      '<script lang="ts">',
      "  import { goto, goto as navigateTo } from '$app/navigation';",
      "  // goto('/commented-out')",
      "  const note = \"goto('/inside-string')\";",
      "  function openUsers() {",
      "    goto('/users');",
      "    navigateTo('/missing');",
      "    window.location.assign('/external-nav');",
      "  }",
      "</script>",
      '<!-- <a href="/ignored-comment">Ignored</a> -->',
      "<nav>",
      '  <a href="/users">Users — 한글</a>',
      "  <a href={'/'}>Home</a>",
      '  <a href="/users/42">Concrete User</a>',
      '  <a href="/users/{user.id}">Interpolated</a>',
      "  <a href={`/users/${user.id}`}>Template</a>",
      "  <a href={dynamicTarget}>Dynamic</a>",
      "  <a {href}>Shorthand</a>",
      '  <a href="details">Relative</a>',
      '  <a href="javascript:void(0)">Script Href</a>',
      '  <a href="https://example.com">External</a>',
      '  <a href="#top">Hash</a>',
      "</nav>",
    ].join("\n");
    const relFile = "src/routes/+page.svelte";
    writeFileSync(join(dir, relFile), source);

    const { ctx } = makeContext(dir, { "/": "route:/", "/users": "route:/users" });
    const edges = extractSvelteComponentNavigation("src/routes/+page.svelte#+page", relFile, ctx);

    const resolved = edges.filter((edge) => edge.to.kind === "screen");
    assert.deepEqual(
      resolved.map((edge) => ({
        kind: edge.kind,
        to: edge.to,
        file: edge.location.file,
        line: edge.location.line,
      })),
      [
        {
          kind: "link",
          to: { kind: "screen", screen: "route:/users" },
          file: relFile,
          line: 13,
        },
        {
          kind: "link",
          to: { kind: "screen", screen: "route:/" },
          file: relFile,
          line: 14,
        },
      ],
    );

    const routeOnly = edges.filter((edge) => edge.to.kind === "route");
    assert.deepEqual(
      routeOnly.map((edge) => edge.to),
      [{ kind: "route", route: "/users/42" }],
    );

    const opaqueLinks = edges.filter((edge) => edge.kind === "link" && edge.to.kind === "opaque");
    assert.equal(opaqueLinks.length, 6);
    assert.deepEqual(
      opaqueLinks.map((edge) => (edge.to.kind === "opaque" ? edge.to.expr.text : "")),
      [
        'href="/users/{user.id}"',
        "href={`/users/${user.id}`}",
        "href={dynamicTarget}",
        "{href}",
        'href="details"',
        'href="javascript:void(0)"',
      ],
    );

    const scriptNavs = edges.filter((edge) => edge.kind === "navigate");
    assert.equal(scriptNavs.length, 3);
    assert.ok(scriptNavs.every((edge) => edge.to.kind === "opaque"));
    assert.deepEqual(
      scriptNavs.map((edge) => (edge.to.kind === "opaque" ? edge.to.expr.text : "")),
      ["goto('/users')", "navigateTo('/missing')", "window.location.assign('/external-nav')"],
    );

    // Byte offsets accurately slice the exact attribute in UTF-8.
    const usersEdge = resolved[0]!;
    const bytes = Buffer.from(source, "utf8");
    assert.equal(
      bytes.subarray(usersEdge.location.start, usersEdge.location.end).toString("utf8"),
      'href="/users"',
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("Angular extracts static routerLink, redirects, external templateUrl, and keeps dynamic and imperative calls unresolved", () => {
  const dir = mkdtempSync(join(tmpdir(), "dui-angular-nav-"));
  try {
    mkdirSync(join(dir, "src/app"), { recursive: true });
    const html = [
      '<!-- <a routerLink="/commented">Commented</a> -->',
      "<nav>",
      '  <a routerLink="/dashboard" href="/dashboard">Dashboard</a>',
      "  <button [routerLink]=\"['/library', 'list']\">Library</button>",
      '  <a routerLink="/legacy">Legacy Redirect</a>',
      '  <a href="/library/list">Static Anchor</a>',
      '  <a href="/unregistered">Unregistered</a>',
      "  <a [routerLink]=\"['/library', item.id]\">Parameterized</a>",
      '  <a routerLink="/library/{{ item.id }}">Interpolated</a>',
      '  <a routerLink="../relative">Relative</a>',
      '  <a href="https://example.org">External</a>',
      "</nav>",
    ].join("\n");
    const ts = [
      "import { Component } from '@angular/core';",
      "@Component({",
      "  selector: 'app-shell',",
      "  templateUrl: './shell.component.html',",
      "})",
      "export class ShellComponent {",
      "  // this.router.navigate(['/ignored']);",
      "  openItem(id: string) {",
      "    this.router.navigate(['/library', id]);",
      "    this.router.navigateByUrl('/dashboard');",
      "  }",
      "}",
    ].join("\n");
    writeFileSync(join(dir, "src/app/shell.component.html"), html);
    writeFileSync(join(dir, "src/app/shell.component.ts"), ts);

    const { ctx, registered } = makeContext(
      dir,
      {
        "/dashboard": "route:/dashboard",
        "/library/list": "route:/library/list",
      },
      [{ from: "/legacy", to: { kind: "route", route: "/dashboard" } }],
    );
    const edges = extractAngularComponentNavigation(
      "src/app/shell.component.ts#ShellComponent",
      "src/app/shell.component.ts",
      "ShellComponent",
      ctx,
    );

    assert.deepEqual(registered, [{ path: "src/app/shell.component.html", language: "html" }]);

    const resolved = edges.filter((edge) => edge.to.kind === "screen");
    assert.deepEqual(
      resolved.map((edge) => ({
        to: edge.to,
        file: edge.location.file,
        line: edge.location.line,
      })),
      [
        {
          to: { kind: "screen", screen: "route:/dashboard" },
          file: "src/app/shell.component.html",
          line: 3,
        },
        {
          to: { kind: "screen", screen: "route:/library/list" },
          file: "src/app/shell.component.html",
          line: 4,
        },
        {
          to: { kind: "screen", screen: "route:/dashboard" },
          file: "src/app/shell.component.html",
          line: 5,
        },
        {
          to: { kind: "screen", screen: "route:/library/list" },
          file: "src/app/shell.component.html",
          line: 6,
        },
      ],
    );

    const routeOnly = edges.filter((edge) => edge.to.kind === "route");
    assert.deepEqual(
      routeOnly.map((edge) => edge.to),
      [{ kind: "route", route: "/unregistered" }],
    );

    const opaqueLinks = edges.filter((edge) => edge.kind === "link" && edge.to.kind === "opaque");
    assert.deepEqual(
      opaqueLinks.map((edge) => (edge.to.kind === "opaque" ? edge.to.expr.text : "")),
      [
        "[routerLink]=\"['/library', item.id]\"",
        'routerLink="/library/{{ item.id }}"',
        'routerLink="../relative"',
      ],
    );

    const scriptNavs = edges.filter((edge) => edge.kind === "navigate");
    assert.equal(scriptNavs.length, 2);
    assert.ok(scriptNavs.every((edge) => edge.location.file === "src/app/shell.component.ts"));
    assert.deepEqual(
      scriptNavs.map((edge) => (edge.to.kind === "opaque" ? edge.to.expr.text : "")),
      ["this.router.navigate(['/library', id])", "this.router.navigateByUrl('/dashboard')"],
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("Angular inline template tracks exact line and byte offsets in the component TypeScript file", () => {
  const dir = mkdtempSync(join(tmpdir(), "dui-angular-inline-"));
  try {
    mkdirSync(join(dir, "src/app"), { recursive: true });
    const ts = [
      "import { Component } from '@angular/core';",
      "@Component({",
      "  selector: 'app-dash',",
      "  template: `",
      "    <main>",
      '      <a routerLink="/library/list">Browse</a>',
      "    </main>",
      "  `,",
      "})",
      "export class DashboardComponent {}",
    ].join("\n");
    const relFile = "src/app/dashboard.component.ts";
    writeFileSync(join(dir, relFile), ts);

    const { ctx } = makeContext(dir, { "/library/list": "route:/library/list" });
    const edges = extractAngularComponentNavigation(
      `${relFile}#DashboardComponent`,
      relFile,
      "DashboardComponent",
      ctx,
    );
    assert.equal(edges.length, 1);
    const edge = edges[0]!;
    assert.deepEqual(edge.to, { kind: "screen", screen: "route:/library/list" });
    assert.equal(edge.location.file, relFile);
    assert.equal(edge.location.line, 6);
    assert.equal(
      Buffer.from(ts, "utf8").subarray(edge.location.start, edge.location.end).toString("utf8"),
      'routerLink="/library/list"',
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("Svelte distinguishes components and respects href spread order", () => {
  const { ctx } = makeContext(".", { "/users": "users" });
  const source = [
    "<script>import A from './Button.svelte';</script>",
    '<A href="/users"/><Area href="/users"/>',
    '한글 <a href="/users" {...props}>go</a>',
    '<a {...props} href="/users">go</a>',
    '<a href="/users">go</a>',
  ].join("\n");
  ctx.readText = () => source;
  const edges = extractSvelteComponentNavigation("home", "home.svelte", ctx);
  assert.deepEqual(
    edges.map((e) => e.to.kind),
    ["opaque", "screen", "screen"],
  );
  const { start, end } = edges[0]!.location;
  assert.equal(Buffer.from(source).subarray(start, end).toString(), 'href="/users" {...props}');
});

test("Angular requires the requested decorator owner and scopes script calls to its class", () => {
  const { ctx } = makeContext(".", { "/users": "users" });
  const other =
    '@Component({template: `<a routerLink="/users">go</a>`}) export class Other { go(){this.router.navigate(["/other"])} }';
  const read = (name: string) => extractAngularComponentNavigation("home", "home.ts", name, ctx);
  ctx.readText = () => other + " export class Home {}";
  assert.deepEqual(read("Home"), []);
  const source = [
    other,
    '@Component({template: `한글 <a routerLink="/users">go</a>`})',
    'class Actual { go(){this.router.navigateByUrl("/users")} }',
    "export { Actual as Home };",
    'location.assign("/outside");',
  ].join("\r\n");
  ctx.readText = () => source;
  const edges = read("Home");
  assert.deepEqual(
    edges.map((e) => e.to.kind),
    ["screen", "opaque"],
  );
  assert.deepEqual(
    edges.map(({ location: { start, end, line } }) => [
      line,
      Buffer.from(source).subarray(start, end).toString(),
    ]),
    [
      [2, 'routerLink="/users"'],
      [3, 'this.router.navigateByUrl("/users")'],
    ],
  );
});

test("Svelte skips expression strings and raw text but retains block markup", () => {
  const { ctx } = makeContext(".", { "/users": "users", "/home": "home" });
  const fake = '<a href="/users">text</a>';
  const real = '<a href="/home">real</a>';
  const source = [
    `{'${fake}'}`,
    `<textarea>${fake}</textarea>`,
    `<title>${fake}</title>`,
    `{#if ok}${real}{/if}`,
    real,
  ].join("\n");
  ctx.readText = () => source;
  const edges = extractSvelteComponentNavigation("Home", "Home.svelte", ctx);
  assert.deepEqual(
    edges.map((e) => [e.location.line, e.to]),
    [4, 5].map((line) => [line, { kind: "screen", screen: "home" }]),
  );
});

test("Angular reads complete direct template literals only when unoverridden", () => {
  const { ctx, registered } = makeContext(".", { "/users": "users", "/home": "home" });
  const fake = 'template: `<a href="/users">fake</a>`';
  const real = 'template: `한글 <a href="/home">real</a>`';
  const url = "templateUrl: './package.json'";
  function read(metadata: string) {
    const source = `@Component({${metadata}}) export class Home {}`;
    ctx.readText = () => source;
    return extractAngularComponentNavigation("Home", "home.ts", "Home", ctx);
  }
  for (const metadata of [
    `${fake}, ...settings`,
    `${fake} + suffix`,
    `${fake}, template: dynamic`,
    `${url}, ...settings`,
    `${url} + suffix`,
    `providers: [{useValue:{${url}}}]`,
  ]) {
    assert.deepEqual(read(metadata), []);
  }
  assert.deepEqual(registered, []);
  const edges = read(`providers:[{provide: CONFIG, useValue:{${fake}}}],\n${real}`);
  assert.deepEqual(
    edges.map((e) => e.to),
    [{ kind: "screen", screen: "home" }],
  );
  const { start, end, line } = edges[0]!.location;
  assert.equal(line, 2);
  assert.equal(
    Buffer.from(ctx.readText("home.ts")).subarray(start, end).toString(),
    'href="/home"',
  );
});
