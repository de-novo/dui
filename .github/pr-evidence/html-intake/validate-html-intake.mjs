import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import puppeteer from 'puppeteer-core';
import { PNG } from 'pngjs';
import pixelmatch from 'pixelmatch';

const repo = '/home/user/dui-html';
const bin = path.join(repo, 'target/debug/dui');
const outRoot = '/home/user/html-validation';
const evidence = path.join(outRoot, 'evidence');
fs.rmSync(outRoot, { recursive: true, force: true });
fs.mkdirSync(evidence, { recursive: true });
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const json = (file, value) => fs.writeFileSync(file, JSON.stringify(value, null, 2));
const run = (cmd, args, options = {}) => execFileSync(cmd, args, { encoding: 'utf8', ...options });

function copySites() {
  const current = path.join(outRoot, 'current');
  const baseline = path.join(outRoot, 'baseline');
  fs.cpSync(path.join(repo, 'site'), current, { recursive: true });
  fs.cpSync(path.join(repo, 'site'), baseline, { recursive: true });
  const index = path.join(baseline, 'index.html');
  let html = fs.readFileSync(index, 'utf8');
  html = html.replace(/<section class="section" id="live-oss-showcase">[\s\S]*?<\/section>/, '');
  html = html.replace(
    '<h1 data-i18n="heroTitle">Make the code the single source of truth for development and UI.</h1>',
    '<h1>Deterministic UI review from your real compiler.</h1>',
  );
  fs.writeFileSync(index, html);
  return { current, baseline };
}

function mapFresh(project, name) {
  const home = path.join(outRoot, `home-${name}`);
  fs.mkdirSync(home, { recursive: true });
  const started = performance.now();
  const stdout = run(bin, ['map', project], { env: { ...process.env, HOME: home } });
  const wallMs = performance.now() - started;
  const parsed = JSON.parse(stdout);
  assert.ok(parsed.output, `${name} archive output`);
  return { archive: parsed.output, home, report: parsed, wallMs };
}

function walk(node, fn) {
  fn(node);
  for (const child of node.children ?? []) walk(child, fn);
}
function modelFacts(archive) {
  const model = JSON.parse(fs.readFileSync(path.join(archive, 'source-model.json'), 'utf8'));
  const graph = JSON.parse(fs.readFileSync(path.join(archive, 'graph.json'), 'utf8'));
  const facts = { img: 0, table: 0, dialog: 0, routes: new Set(), overlay: false, present: 0, text: '' };
  for (const screen of model.screens) facts.routes.add(screen.route);
  for (const edge of model.edges) if (edge.kind === 'present') facts.present += 1;
  for (const component of model.components) {
    walk(component.root, (node) => {
      if (node.tag === 'img') facts.img += 1;
      if (node.tag === 'table') facts.table += 1;
      if (node.tag === 'dialog') facts.dialog += 1;
      if (node.kind === 'text') facts.text += node.parts.map((p) => p.value ?? '').join('') + '\n';
    });
  }
  facts.assets = fs.readdirSync(archive).filter((name) => name.startsWith('asset-'));
  facts.nodeLabels = graph.nodes.map((node) => node.label);
  return facts;
}
function checkArchive(mapped, name) {
  const facts = modelFacts(mapped.archive);
  for (const route of ['/', '/examples.html', '/architecture.html', '/cli.html'])
    assert.ok(facts.routes.has(route), `${name} route ${route}`);
  assert.ok(facts.routes.has('/examples.html#overlay:manifest-dialog'), `${name} overlay screen`);
  assert.ok(facts.img >= 3, `${name} local images in model`);
  assert.ok(facts.table >= 3, `${name} semantic tables in model`);
  assert.ok(facts.dialog >= 1, `${name} native dialog in model`);
  assert.ok(facts.present >= 1, `${name} declarative present edge`);
  assert.ok(facts.assets.length >= 4, `${name} archived image assets`);
  return facts;
}

async function waitServerUrl(server) {
  let out = '';
  return await new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(Error('dui open did not print a URL')), 8000);
    server.stdout.on('data', (chunk) => {
      out += String(chunk);
      const match = out.match(/http:\/\/127\.0\.0\.1:\d+/);
      if (match) {
        clearTimeout(timer);
        resolve(match[0]);
      }
    });
    server.on('exit', () => reject(Error(`dui open exited: ${out}`)));
  });
}
async function fetchJson(url) {
  const response = await fetch(url);
  if (!response.ok) throw Error(`${url}: ${response.status}`);
  return response.json();
}

async function measureHot(project, archive, home) {
  const server = spawn(bin, ['open', archive, '--no-open'], {
    env: { ...process.env, HOME: home },
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  try {
    const url = await waitServerUrl(server);
    const runs = await fetchJson(`${url}/archive/runs.json`);
    const runKey = runs[0]?.key;
    assert.ok(runKey, 'viewer run key');
    const api = `${url}/api/source-model?run=${encodeURIComponent(runKey)}`;
    let state;
    for (let i = 0; i < 200; i++) {
      state = await fetchJson(api);
      if (state.watch?.status === 'ready') break;
      await sleep(15);
    }
    assert.equal(state?.watch?.status, 'ready', 'HTML watcher ready');
    const file = path.join(project, 'index.html');
    const original = fs.readFileSync(file, 'utf8');
    const samples = [];
    try {
      for (let i = 0; i < 10; i++) {
        const marker = `HTML hot save ${i}`;
        const current = fs.readFileSync(file, 'utf8');
        const next = current.replace(
          /HTML hot save \d+|Make the code the single source of truth for development and UI\./,
          marker,
        );
        fs.writeFileSync(file, next);
        const written = performance.now();
        const before = state.revision;
        let result;
        for (;;) {
          result = await fetchJson(api);
          if (result.revision > before) break;
          if (performance.now() - written > 5000) throw Error('hot revision timeout');
          await sleep(5);
        }
        samples.push(performance.now() - written);
        state = result;
      }
    } finally {
      fs.writeFileSync(file, original);
    }
    samples.sort((a, b) => a - b);
    const pct = (p) => samples[Math.min(samples.length - 1, Math.ceil((p / 100) * samples.length) - 1)];
    return {
      timer: 'completion of each HTML file write until the changed in-memory source-model revision was visible from /api/source-model on the same Linux VM; excludes browser paint',
      samplesMs: samples.map((v) => Math.round(v * 10) / 10),
      medianMs: Math.round(pct(50) * 10) / 10,
      p95Ms: Math.round(pct(95) * 10) / 10,
      maxMs: Math.round(samples.at(-1) * 10) / 10,
    };
  } finally {
    server.kill();
  }
}

function staticServer(root) {
  const types = { '.html': 'text/html', '.css': 'text/css', '.js': 'text/javascript', '.png': 'image/png', '.svg': 'image/svg+xml' };
  const server = http.createServer((req, res) => {
    const url = new URL(req.url, 'http://x');
    let file = path.normalize(decodeURIComponent(url.pathname)).replace(/^\/+/, '');
    if (!file || file.endsWith('/')) file += 'index.html';
    const full = path.join(root, file);
    if (!full.startsWith(root) || !fs.existsSync(full) || !fs.statSync(full).isFile()) {
      res.writeHead(404); res.end('not found'); return;
    }
    res.writeHead(200, { 'content-type': types[path.extname(full)] ?? 'application/octet-stream' });
    fs.createReadStream(full).pipe(res);
  });
  return new Promise((resolve) => server.listen(0, '127.0.0.1', () => resolve({ server, port: server.address().port })));
}

function comparePngs(aPath, bPath) {
  const a = PNG.sync.read(fs.readFileSync(aPath));
  const b = PNG.sync.read(fs.readFileSync(bPath));
  if (a.width !== b.width || a.height !== b.height) {
    return { comparable: false, reason: `${a.width}x${a.height} != ${b.width}x${b.height}` };
  }
  const diff = new PNG({ width: a.width, height: a.height });
  const mismatched = pixelmatch(a.data, b.data, diff.data, a.width, a.height, { threshold: 0.12 });
  return { comparable: true, width: a.width, height: a.height, mismatchedPixels: mismatched, pixelRatio: 1 - mismatched / (a.width * a.height) };
}
const norm = (s) => s.replace(/\s+/g, ' ').trim();
const attrSelector = (id) => `[data-id="${id.replace(/\\/g, "\\\\").replace(/"/g, "\\\"")}"]`;

async function cardState(page, id) {
  return await page.evaluate((id) => {
    const host = document.querySelector(`[data-id="${CSS.escape(id)}"] .approximate-model-content`);
    if (!host?.shadowRoot) return null;
    return {
      text: host.shadowRoot.textContent.replace(/\s+/g, ' ').trim(),
      images: [...host.shadowRoot.querySelectorAll('img')].map((img) => ({ alt: img.alt, complete: img.complete, width: img.naturalWidth, height: img.naturalHeight, src: img.src })),
      tables: host.shadowRoot.querySelectorAll('table').length,
      dialog: Boolean(host.shadowRoot.querySelector('dialog')),
      unresolved: document.querySelector(`[data-id="${CSS.escape(id)}"] .approximate-model-unresolved`)?.textContent ?? '',
      rect: host.getBoundingClientRect().toJSON(),
      logicalWidth: host.dataset.logicalWidth,
      logicalHeight: host.dataset.logicalHeight,
    };
  }, id);
}
async function forceOneToOne(page, id) {
  await page.evaluate((id) => {
    const node = document.querySelector(`[data-id="${CSS.escape(id)}"]`);
    const viewport = document.querySelector('.react-flow__viewport');
    if (!node || !viewport) return;
    const nums = [...node.style.transform.matchAll(/-?\d+(?:\.\d+)?/g)].map((m) => Number(m[0]));
    const x = nums[0] ?? 0, y = nums[1] ?? 0;
    viewport.style.transform = `translate(${205 - x}px, ${24 - y}px) scale(1)`;
  }, id);
  await sleep(150);
}
async function screenshotCard(page, id, file) {
  await forceOneToOne(page, id);
  const handle = await page.$(`${attrSelector(id)} .approximate-model-content`);
  if (!handle) throw Error(`no card model host for ${id}`);
  await handle.screenshot({ path: file });
}

async function visualEvidence(project, archive, home, facts) {
  const server = spawn(bin, ['open', archive, '--no-open'], {
    env: { ...process.env, HOME: home }, stdio: ['ignore', 'pipe', 'pipe'],
  });
  const { server: staticHttp, port } = await staticServer(project);
  const result = { routes: {}, overlay: {}, videos: [] };
  try {
    const viewerUrl = await waitServerUrl(server);
    const browser = await puppeteer.launch({
      executablePath: '/usr/bin/google-chrome', headless: true,
      args: ['--no-sandbox', '--disable-dev-shm-usage', '--hide-scrollbars'], protocolTimeout: 120000,
    });
    try {
      const cases = [
        { name: 'desktop', width: 1440, height: 920, browserWidth: 1620, browserHeight: 1080 },
        { name: 'mobile', width: 390, height: 844, browserWidth: 900, browserHeight: 980 },
      ];
      const routes = [
        ['/', 'route:/', 'index'],
        ['/examples.html', 'route:/examples.html', 'examples'],
        ['/architecture.html', 'route:/architecture.html', 'architecture'],
        ['/cli.html', 'route:/cli.html', 'cli'],
      ];
      for (const dimension of cases) {
        const page = await browser.newPage();
        await page.setViewport({ width: dimension.width, height: dimension.height, deviceScaleFactor: 1 });
        const cardPage = await browser.newPage();
        await cardPage.setViewport({ width: dimension.browserWidth, height: dimension.browserHeight, deviceScaleFactor: 1 });
        const query = `width=${dimension.width}&height=${dimension.height}`;
        await cardPage.goto(`${viewerUrl}/?${query}`, { waitUntil: 'domcontentloaded', timeout: 20000 });
        await cardPage.waitForSelector('.react-flow__node .approximate-model-content', { timeout: 15000 });
        for (const [route, id, slug] of routes) {
          await page.goto(`http://127.0.0.1:${port}${route}`, { waitUntil: 'domcontentloaded', timeout: 15000 });
          await sleep(150);
          const ref = path.join(evidence, `${dimension.name}-${slug}-reference.png`);
          const card = path.join(evidence, `${dimension.name}-${slug}-card.png`);
          await page.screenshot({ path: ref });
          await screenshotCard(cardPage, id, card);
          const refText = norm(await page.evaluate(() => document.body.innerText));
          const state = await cardState(cardPage, id);
          const referenceLines = [...new Set(refText.split(/(?<=[.!?])\s+|\s{2,}/).map(norm).filter((line) => line.length >= 18))];
          const covered = referenceLines.filter((line) => state?.text.includes(line)).length;
          const pixel = comparePngs(ref, card);
          result.routes[`${dimension.name}:${route}`] = {
            reference: ref, card, pixel,
            semantic: {
              referenceLines: referenceLines.length,
              coveredLines: covered,
              lineCoverage: referenceLines.length ? covered / referenceLines.length : 0,
              cardImages: state?.images ?? [], cardTables: state?.tables ?? 0,
              logicalWidth: state?.logicalWidth, logicalHeight: state?.logicalHeight,
              unresolved: state?.unresolved ?? '', cardTextSample: state?.text.slice(0, 500) ?? '',
              referenceTextSample: refText.slice(0, 500),
            },
          };
        }
        // Overlay: open the native reference dialog and capture the separate overlay card.
        await page.goto(`http://127.0.0.1:${port}/examples.html`, { waitUntil: 'domcontentloaded' });
        await page.evaluate(() => document.querySelector('[data-open-dialog="manifest-dialog"]')?.click());
        await sleep(200);
        const ref = path.join(evidence, `${dimension.name}-overlay-reference.png`);
        const card = path.join(evidence, `${dimension.name}-overlay-card.png`);
        await page.screenshot({ path: ref });
        const overlayId = 'route:/examples.html#overlay:manifest-dialog';
        await screenshotCard(cardPage, overlayId, card);
        const overlayState = await cardState(cardPage, overlayId);
        const refDialogText = norm(await page.evaluate(() => document.querySelector('dialog')?.innerText ?? ''));
        result.overlay[dimension.name] = {
          reference: ref, card, referenceDialogText: refDialogText,
          cardText: overlayState?.text ?? '', dialog: overlayState?.dialog ?? false,
          semanticPass: Boolean(overlayState?.dialog && refDialogText && overlayState?.text.replace(/\s+/g, '').includes(refDialogText.slice(0, 80).replace(/\s+/g, ''))),
          semanticMethod: 'dialog tag and whitespace-insensitive reference text containment',
          logicalWidth: overlayState?.logicalWidth, logicalHeight: overlayState?.logicalHeight,
        };
        await page.close(); await cardPage.close();
      }
    } finally { await browser.close(); }
  } finally {
    server.kill(); staticHttp.close();
  }
  return result;
}

const { current, baseline } = copySites();
const currentMap = mapFresh(current, 'current');
const baselineMap = mapFresh(baseline, 'baseline');
const currentFacts = checkArchive(currentMap, 'current');
const baselineFacts = checkArchive(baselineMap, 'baseline');
const hot = await measureHot(current, currentMap.archive, currentMap.home);
const visual = await visualEvidence(current, currentMap.archive, currentMap.home, currentFacts);
const summary = {
  environment: { runner: 'Boat bx_wyce7t7e Linux x86_64', chrome: run('/usr/bin/google-chrome', ['--version']).trim(), node: process.version, rust: run('rustc', ['--version']).trim() },
  current: { archive: currentMap.archive, wallMs: Math.round(currentMap.wallMs * 10) / 10, facts: { ...currentFacts, routes: [...currentFacts.routes] } },
  baseline: { archive: baselineMap.archive, wallMs: Math.round(baselineMap.wallMs * 10) / 10, facts: { ...baselineFacts, routes: [...baselineFacts.routes] } },
  hot, visual,
};
json(path.join(evidence, 'summary.json'), summary);
console.log(JSON.stringify({ ok: true, evidence, hot, current: summary.current.facts, baseline: summary.baseline.facts }, null, 2));
