// Mounted measurement of the merged public login-guard fixture.
// A save counts only when the card shows the marker. Every attempt stays in the stats.
import { execFileSync, spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync, rmSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { withChromiumPage } from "file:///home/user/dui/scripts/chromium-page.mts";

const EXPECTED_SHA = "3de7019f1b9c8c2c178fd14d5853c5c0b13e0f002a59b04ce76422bb7b94d666";
const PRODUCT = "f4a8e05fd373f78ff79158076affcabbeaca120b";
const fixturePath = "/home/user/dui/crates/dui-lang-typescript/tests/fixtures/login-guard-public.tsx";
const binary = process.env.DUI_BIN ?? "/home/user/dui/target/debug/dui";
const outDir = process.env.MEASURE_OUT ?? "/tmp/measure-f4a8e05";
const GATE_MS = 66;
const viewports = [
  { name: "1440", width: 1440, height: 920 },
  { name: "390", width: 390, height: 844 },
] as const;

type Probe = {
  text: string;
  placeholders: string[];
  email: boolean;
  emailType: string | null;
  submit: string | null;
  submitType: string | null;
  review: boolean;
  cards: number;
};

const probeJs = `(() => {
  const cards = [...document.querySelectorAll('.screen-card,.mobile-deck-card')];
  const card = cards.find((c) => c.dataset.selected === 'true' || c.classList.contains('selected')) ?? cards[0];
  const frame = card?.querySelector('.approximate-model-content');
  const shadow = frame?.shadowRoot;
  if (!shadow) return { text: '', placeholders: [], email: false, emailType: null, submit: null, submitType: null, review: false, cards: cards.length };
  const email = shadow.querySelector('input[type="email"]');
  const submit = shadow.querySelector('button[type="submit"]');
  const text = [...shadow.children].filter((el) => el.tagName !== 'STYLE').map((el) => el.textContent).join(' ').replace(/\\s+/g, ' ').trim();
  return {
    text,
    placeholders: [...shadow.querySelectorAll('.dui-placeholder')].map((el) => (el.textContent || '').trim()),
    email: Boolean(email),
    emailType: email ? email.getAttribute('type') : null,
    submit: submit ? (submit.textContent || '').replace(/\\s+/g, ' ').trim() : null,
    submitType: submit ? submit.getAttribute('type') : null,
    review: text.includes('Review profile'),
    cards: cards.length,
  };
})()`;

function sha256(bytes: Buffer | string) {
  return createHash("sha256").update(bytes).digest("hex");
}

function percentile(values: number[], p: number) {
  if (values.length === 0) return null;
  const sorted = [...values].sort((a, b) => a - b);
  const index = Math.min(sorted.length - 1, Math.max(0, Math.ceil((p / 100) * sorted.length) - 1));
  return Number(sorted[index].toFixed(1));
}

function median(values: number[]) {
  return percentile(values, 50);
}

function readModel(archive: string) {
  const model = JSON.parse(readFileSync(join(archive, "source-model.json"), "utf8"));
  const component = (model.components ?? []).find((item: { name?: string }) => item.name === "Access") ?? model.components?.[0];
  const slots = component?.slots ?? [];
  const record = slots.find((slot: { name?: string }) => slot.name === "record");
  const guard = slots.find((slot: { name?: string }) => slot.name === "needsPrompt");
  const screen = (model.screens ?? [])[0];
  return {
    screenId: screen?.id ?? null,
    recordId: record?.id ?? null,
    guardId: guard?.id ?? null,
    guardInitial: guard?.initial ?? null,
  };
}

function mapProject(project: string, home: string) {
  const child = spawn(binary, ["map", project, "--entry", "Access.tsx"], {
    env: { ...process.env, HOME: home, DUI_CHROMIUM: "/absent" },
    stdio: ["ignore", "pipe", "pipe"],
  });
  let stdout = "";
  let stderr = "";
  child.stdout.on("data", (chunk) => {
    stdout += String(chunk);
  });
  child.stderr.on("data", (chunk) => {
    stderr += String(chunk);
  });
  return new Promise<{ archive: string; stderr: string }>((resolve, reject) => {
    const timer = setTimeout(() => {
      child.kill("SIGTERM");
      reject(Error(`map timed out\n${stderr.slice(-1500)}`));
    }, 60_000);
    child.on("exit", (code) => {
      clearTimeout(timer);
      if (code !== 0) reject(Error(`map exit ${code}\n${stderr}\n${stdout}`));
      else resolve({ archive: (JSON.parse(stdout) as { output: string }).output, stderr });
    });
  });
}

function startOpen(archive: string, home: string) {
  const child = spawn(binary, ["open", archive, "--no-open"], {
    env: { ...process.env, HOME: home, DUI_CHROMIUM: "/absent" },
    stdio: ["ignore", "pipe", "pipe"],
  });
  let stderr = "";
  child.stderr.on("data", (chunk) => {
    stderr += String(chunk);
  });
  const url = new Promise<string>((resolve, reject) => {
    const timer = setTimeout(() => reject(Error(`open timed out\n${stderr.slice(-1500)}`)), 20_000);
    createInterface({ input: child.stdout }).on("line", (line) => {
      const match = line.match(/http:\/\/127\.0\.0\.1:\d+/);
      if (match) {
        clearTimeout(timer);
        resolve(match[0]);
      }
    });
    child.on("exit", (code) => {
      clearTimeout(timer);
      reject(Error(`open exited ${code}\n${stderr.slice(-1500)}`));
    });
  });
  return { child, url, stderr: () => stderr };
}

async function shoot(call: (method: string, params?: Record<string, unknown>) => Promise<Record<string, unknown>>, file: string) {
  const shot = await call("Page.captureScreenshot", { format: "png" });
  const bytes = Buffer.from(String(shot.data), "base64");
  writeFileSync(file, bytes);
  return { file: file.slice(outDir.length + 1), bytes: bytes.length, sha256: sha256(bytes) };
}

async function readProbe(call: (method: string, params?: Record<string, unknown>) => Promise<Record<string, unknown>>) {
  const value = await call("Runtime.evaluate", { expression: probeJs, returnByValue: true });
  return (value.result as { value?: Probe } | undefined)?.value;
}

async function openAndProbe(
  page: { call: (method: string, params?: Record<string, unknown>) => Promise<Record<string, unknown>> },
  base: string,
  screen: string,
  state: string | null,
  width: number,
  height: number,
  ready: (probe: Probe) => boolean,
) {
  const target = new URL(base);
  target.searchParams.set("view", "overview");
  target.searchParams.set("screen", screen);
  if (state) target.searchParams.set("state", state);
  target.searchParams.set("width", String(width));
  target.searchParams.set("height", String(height));
  await page.call("Emulation.setDeviceMetricsOverride", {
    width,
    height,
    deviceScaleFactor: 1,
    mobile: width < 600,
  });
  await page.call("Page.navigate", { url: String(target) });
  const start = performance.now();
  let last: Probe | undefined;
  for (;;) {
    last = await readProbe(page.call);
    if (last && last.cards > 0 && ready(last)) return { probe: last, observed: true, ms: performance.now() - start };
    if (performance.now() - start > 20_000) return { probe: last ?? null, observed: false, ms: performance.now() - start };
    await new Promise((resolve) => setTimeout(resolve, 20));
  }
}

function unresolved(probe: Probe) {
  return probe.cards > 0 && probe.placeholders.some((item) => item.includes("needsPrompt")) && !probe.email && !probe.submit && !probe.review;
}

function form(probe: Probe) {
  return probe.email && probe.emailType === "email" && probe.submitType === "submit" && probe.submit === "Continue" && !probe.review && !probe.placeholders.some((item) => item.includes("needsPrompt"));
}

async function main() {
  const fixture = readFileSync(fixturePath);
  const fixtureSha = sha256(fixture);
  if (fixtureSha !== EXPECTED_SHA) throw Error(`fixture sha ${fixtureSha}`);
  const binaryVersion = execFileSync(binary, ["--version"], { encoding: "utf8" }).trim();
  mkdirSync(outDir, { recursive: true });
  const stage = mkdtempSync(join(tmpdir(), "dui-guard-"));
  const bareProject = join(stage, "bare");
  const configuredProject = join(stage, "configured");
  mkdirSync(bareProject);
  mkdirSync(configuredProject);
  writeFileSync(join(bareProject, "Access.tsx"), fixture);
  writeFileSync(join(configuredProject, "Access.tsx"), fixture);
  const bareMap = await mapProject(bareProject, join(stage, "bare-home"));
  const bareModel = readModel(bareMap.archive);
  if (!bareModel.recordId || !bareModel.screenId) throw Error(`missing ids ${JSON.stringify(bareModel)}`);
  const inputs = {
    defaultState: "nullRecord",
    states: {
      nullRecord: { slots: { [bareModel.recordId]: null } },
      present: { slots: { [bareModel.recordId]: { id: "person" } } },
    },
  };
  writeFileSync(join(configuredProject, "inputs.json"), JSON.stringify(inputs));
  writeFileSync(join(configuredProject, "dui.json"), JSON.stringify({ sourceInputs: "inputs.json" }));
  const configuredMap = await mapProject(configuredProject, join(stage, "configured-home"));
  const configuredModel = readModel(configuredMap.archive);
  const bareOpen = startOpen(bareMap.archive, join(stage, "bare-open"));
  const configuredOpen = startOpen(configuredMap.archive, join(stage, "configured-open"));
  const bareUrl = await bareOpen.url;
  const configuredUrl = await configuredOpen.url;
  try {
    const viewed = await withChromiumPage(async (page) => {
      const cases = [];
      for (const viewport of viewports) {
        const unknown = await openAndProbe(page, bareUrl, bareModel.screenId!, null, viewport.width, viewport.height, unresolved);
        const unknownShot = await shoot(page.call, join(outDir, `unknown-${viewport.name}.png`));
        const suppliedNull = await openAndProbe(page, configuredUrl, configuredModel.screenId!, "nullRecord", viewport.width, viewport.height, form);
        const nullShot = await shoot(page.call, join(outDir, `null-${viewport.name}.png`));
        const present = await openAndProbe(page, configuredUrl, configuredModel.screenId!, "present", viewport.width, viewport.height, unresolved);
        const presentShot = await shoot(page.call, join(outDir, `present-${viewport.name}.png`));
        cases.push({
          ...viewport,
          unknown: { pass: unknown.observed, probe: unknown.probe, image: unknownShot },
          suppliedNull: { pass: suppliedNull.observed, probe: suppliedNull.probe, image: nullShot },
          nonNull: { pass: present.observed, probe: present.probe, image: presentShot, predicateSupplied: false },
        });
      }
      const sourcePath = join(configuredProject, "Access.tsx");
      const saves = [];
      for (const viewport of viewports) {
        writeFileSync(sourcePath, fixture);
        const reset = await openAndProbe(page, configuredUrl, configuredModel.screenId!, "nullRecord", viewport.width, viewport.height, form);
        if (!reset.observed) {
          saves.push({ ...viewport, ready: false, samples: [], note: "form was not mounted; no sample is a success" });
          continue;
        }
        const samples = [];
        let source = fixture.toString("utf8");
        for (let i = 1; i <= 10; i++) {
          const marker = `Continue ${String(i).padStart(2, "0")}`;
          const next = source.replace(/>Continue(?: \d\d)?<\/button>/, `>${marker}</button>`);
          const insideBranch = next.includes(`>${marker}</button>`) && next.includes("needsPrompt ?");
          writeFileSync(sourcePath, next);
          const started = performance.now();
          let probe: Probe | undefined;
          let observed = false;
          for (;;) {
            probe = await readProbe(page.call);
            if (probe && probe.submit === marker && probe.email && !probe.review) {
              observed = true;
              break;
            }
            if (performance.now() - started > 8_000) break;
            await new Promise((resolve) => setTimeout(resolve, 8));
          }
          const ms = Number((performance.now() - started).toFixed(1));
          const reflected = insideBranch && observed;
          const image = await shoot(page.call, join(outDir, `save-${viewport.name}-${String(i).padStart(2, "0")}.png`));
          samples.push({
            iteration: i,
            marker,
            insideBranch,
            status: reflected ? "reflected" : "missed",
            observed,
            ms,
            within66: reflected && ms <= GATE_MS,
            probe: probe ?? null,
            image,
          });
          source = next;
        }
        const times = samples.map((sample) => sample.ms);
        saves.push({
          ...viewport,
          ready: true,
          attempted: samples.length,
          reflected: samples.filter((sample) => sample.status === "reflected").length,
          missed: samples.filter((sample) => sample.status !== "reflected").length,
          over66: samples.filter((sample) => !sample.within66).length,
          allAttemptMedianMs: median(times),
          allAttemptP95Ms: percentile(times, 95),
          samples,
        });
      }
      return { cases, saves };
    });
    const result = {
      measuredAt: new Date().toISOString(),
      host: "bx_uvqn28uh",
      product: PRODUCT,
      binaryVersion,
      mergedMain: "b0c4817e68d9964ebc19e0966b1effeda54b9420",
      suites: {
        rust: "cargo test -p dui-lang-typescript --offline --test derived_guard: 8 passed",
        canvas: "node v24.22.1 --test apps/canvas/tests/model-expressions.test.mts: 10 passed, 0 failed",
      },
      publicFixtureSha256: fixtureSha,
      priorBinary: "e96246b63827bc9a20ba26b9cbb1c2369f4227b1 does not measure this tree",
      gateMs: GATE_MS,
      rule: "Every save attempt is in the median and p95. A sample is reflected only when the mounted card shows that marker.",
      model: { bare: bareModel, configured: configuredModel },
      cases: viewed.cases,
      saves: viewed.saves,
    };
    writeFileSync(join(outDir, "results.json"), JSON.stringify(result, null, 2));
    const summary = {
      cases: viewed.cases.map((item) => ({
        width: item.name,
        unknown: item.unknown.pass,
        suppliedNull: item.suppliedNull.pass,
        nonNull: item.nonNull.pass,
      })),
      saves: viewed.saves.map((item) => ({
        width: item.name,
        reflected: item.reflected,
        missed: item.missed,
        median: item.allAttemptMedianMs,
        p95: item.allAttemptP95Ms,
        over66: item.over66,
      })),
    };
    console.log(JSON.stringify(summary));
  } finally {
    bareOpen.child.kill("SIGTERM");
    configuredOpen.child.kill("SIGTERM");
    rmSync(stage, { recursive: true, force: true });
  }
}

await main();
