// Mounted measurement for the public login-guard fixture. Success is only a DOM observation.
import { spawn, type ChildProcess } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync, rmSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { withChromiumPage } from "file:///home/user/dui/scripts/chromium-page.mts";

const EXPECTED_SHA = "3de7019f1b9c8c2c178fd14d5853c5c0b13e0f002a59b04ce76422bb7b94d666";
const fixturePath = "/home/user/dui/crates/dui-lang-typescript/tests/fixtures/login-guard-public.tsx";
const beforeBin = process.env.DUI_BEFORE ?? "/tmp/dui-before";
const afterBin = process.env.DUI_AFTER ?? "/tmp/dui-after";
const outDir = process.env.MEASURE_OUT ?? "/tmp/measure-508";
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
  logoAlt: string | null;
  review: boolean;
  cards: number;
};

const probeJs = `(() => {
  const cards = [...document.querySelectorAll('.screen-card,.mobile-deck-card')];
  const card = cards.find((c) => c.dataset.selected === 'true' || c.classList.contains('selected')) ?? cards[0];
  const frame = card?.querySelector('.approximate-model-content');
  const shadow = frame?.shadowRoot;
  if (!shadow) return { text: '', placeholders: [], email: false, emailType: null, submit: null, submitType: null, logoAlt: null, review: false, cards: cards.length };
  const email = shadow.querySelector('input[type="email"]');
  const submit = shadow.querySelector('button[type="submit"]');
  const logo = shadow.querySelector('img');
  const text = [...shadow.children].filter((el) => el.tagName !== 'STYLE').map((el) => el.textContent).join(' ').replace(/\\s+/g, ' ').trim();
  const placeholders = [...shadow.querySelectorAll('.dui-placeholder')].map((el) => (el.textContent || '').trim());
  return {
    text,
    placeholders,
    email: Boolean(email),
    emailType: email ? email.getAttribute('type') : null,
    submit: submit ? (submit.textContent || '').replace(/\\s+/g, ' ').trim() : null,
    submitType: submit ? submit.getAttribute('type') : null,
    logoAlt: logo ? logo.getAttribute('alt') : null,
    review: text.includes('Review profile'),
    cards: cards.length,
  };
})()`;

function sha256(bytes: Buffer | string) {
  return createHash("sha256").update(bytes).digest("hex");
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
    recordInitial: record?.initial ?? null,
  };
}

function mapProject(bin: string, project: string, home: string) {
  const child = spawn(bin, ["map", project, "--entry", "Access.tsx"], {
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
  return new Promise<{ archive: string; stdout: string; stderr: string }>((resolve, reject) => {
    const timer = setTimeout(() => {
      child.kill("SIGTERM");
      reject(Error(`map timed out\n${stderr.slice(-2000)}`));
    }, 60_000);
    child.on("exit", (code) => {
      clearTimeout(timer);
      if (code !== 0) {
        reject(Error(`map exit ${code}\n${stderr}\n${stdout}`));
        return;
      }
      const parsed = JSON.parse(stdout) as { output?: string };
      if (!parsed.output) reject(Error(`map had no output\n${stdout}`));
      else resolve({ archive: parsed.output, stdout, stderr });
    });
  });
}

function startOpen(bin: string, archive: string, home: string) {
  const child = spawn(bin, ["open", archive, "--no-open"], {
    env: { ...process.env, HOME: home, DUI_CHROMIUM: "/absent" },
    stdio: ["ignore", "pipe", "pipe"],
  });
  let stderr = "";
  child.stderr.on("data", (chunk) => {
    stderr += String(chunk);
  });
  const url = new Promise<string>((resolve, reject) => {
    const timer = setTimeout(() => reject(Error(`dui open timed out\n${stderr.slice(-2000)}`)), 20_000);
    createInterface({ input: child.stdout }).on("line", (line) => {
      const match = line.match(/http:\/\/127\.0\.0\.1:\d+/);
      if (match) {
        clearTimeout(timer);
        resolve(match[0]);
      }
    });
    child.on("exit", (code) => {
      clearTimeout(timer);
      reject(Error(`dui open exited ${code}\n${stderr.slice(-2000)}`));
    });
  });
  return { child, url, stderr: () => stderr };
}

async function shoot(call: (method: string, params?: Record<string, unknown>) => Promise<Record<string, unknown>>, file: string) {
  const shot = await call("Page.captureScreenshot", { format: "png" });
  const bytes = Buffer.from(String(shot.data), "base64");
  writeFileSync(file, bytes);
  return { file, bytes: bytes.length, sha256: sha256(bytes) };
}

async function openAndProbe(
  page: { call: (method: string, params?: Record<string, unknown>) => Promise<Record<string, unknown>> },
  base: string,
  screen: string,
  state: string | null,
  width: number,
  height: number,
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
  let last: Probe = {
    text: "",
    placeholders: [],
    email: false,
    emailType: null,
    submit: null,
    submitType: null,
    logoAlt: null,
    review: false,
    cards: 0,
  };
  for (;;) {
    const value = await page.call("Runtime.evaluate", { expression: probeJs, returnByValue: true });
    last = ((value.result as { value?: Probe } | undefined)?.value ?? last) as Probe;
    if (last.cards > 0 && (last.text.length > 0 || last.placeholders.length > 0 || last.email)) return last;
    if (performance.now() - start > 20_000) return last;
    await new Promise((resolve) => setTimeout(resolve, 50));
  }
}

async function waitProbe(
  page: { call: (method: string, params?: Record<string, unknown>) => Promise<Record<string, unknown>> },
  predicate: (probe: Probe) => boolean,
  timeout: number,
) {
  const start = performance.now();
  let last: Probe | undefined;
  for (;;) {
    const value = await page.call("Runtime.evaluate", { expression: probeJs, returnByValue: true });
    last = (value.result as { value?: Probe } | undefined)?.value;
    if (last && predicate(last)) return { probe: last, ms: performance.now() - start, observed: true };
    if (performance.now() - start > timeout) return { probe: last, ms: performance.now() - start, observed: false };
    await new Promise((resolve) => setTimeout(resolve, 40));
  }
}

function classifyStatic(kind: "unknown" | "null", label: "before" | "after", probe: Probe) {
  const guard = probe.placeholders.some((item) => item.includes("needsPrompt"));
  const form = probe.email && probe.emailType === "email" && probe.submitType === "submit" && (probe.submit ?? "").includes("Continue") && !probe.review;
  if (probe.cards < 1) {
    return { expected: "a mounted card", pass: false, observedGuard: guard, observedForm: form };
  }
  if (kind === "unknown") {
    return {
      expected: "unresolved guard, no form",
      pass: guard && !probe.email && !probe.submit && !probe.review,
      observedGuard: guard,
      observedForm: form,
    };
  }
  if (label === "before") {
    return {
      expected: "binding absent, form not mounted",
      pass: !form && !probe.review && (guard || probe.text.length > 0),
      observedGuard: guard,
      observedForm: form,
    };
  }
  return {
    expected: "email input and Continue submit, no review arm",
    pass: form && !guard,
    observedGuard: guard,
    observedForm: form,
  };
}

async function staticCase(
  page: { call: (method: string, params?: Record<string, unknown>) => Promise<Record<string, unknown>> },
  base: string,
  screen: string,
  state: string | null,
  label: "before" | "after",
  kind: "unknown" | "null",
) {
  const shots = [];
  const views = [];
  for (const viewport of viewports) {
    const probe = await openAndProbe(page, base, screen, state, viewport.width, viewport.height);
    const file = join(outDir, `${label}-${kind}-${viewport.name}.png`);
    const image = await shoot(page.call, file);
    const verdict = classifyStatic(kind, label, probe);
    views.push({ ...viewport, urlState: state, probe, image, verdict });
    shots.push(file);
  }
  return { views, shots };
}

async function saveLoop(
  page: { call: (method: string, params?: Record<string, unknown>) => Promise<Record<string, unknown>> },
  base: string,
  screen: string,
  sourcePath: string,
  original: string,
  viewport: (typeof viewports)[number],
) {
  const opened = await openAndProbe(page, base, screen, "nullRecord", viewport.width, viewport.height);
  const ready = opened.email && (opened.submit ?? "") === "Continue" && !opened.review;
  const samples = [];
  if (!ready) {
    return { ready: false, opened, samples, note: "form was not mounted before the save loop; no sample is a success" };
  }
  let source = original;
  for (let i = 1; i <= 10; i++) {
    const marker = `Continue ${String(i).padStart(2, "0")}`;
    const next = source.replace(/>Continue(?: \d\d)?<\/button>/, `>${marker}</button>`);
    const insideBranch = next.includes(`>${marker}</button>`) && next.includes("needsPrompt ?");
    const started = performance.now();
    writeFileSync(sourcePath, next);
    const waited = await waitProbe(page, (probe) => probe.submit === marker && probe.email && !probe.review, 8_000);
    const status = insideBranch && waited.observed ? "reflected" : "missed";
    const frame = join(outDir, `save-${viewport.name}-${String(i).padStart(2, "0")}.png`);
    const image = await shoot(page.call, frame);
    samples.push({
      iteration: i,
      marker,
      insideBranch,
      status,
      observed: waited.observed,
      ms: waited.observed ? Number(waited.ms.toFixed(1)) : null,
      elapsedMs: Number((performance.now() - started).toFixed(1)),
      probe: waited.probe ?? null,
      image,
    });
    source = next;
  }
  writeFileSync(sourcePath, original);
  return {
    ready: true,
    opened,
    samples,
    reflected: samples.filter((sample) => sample.status === "reflected").length,
    missed: samples.filter((sample) => sample.status !== "reflected").length,
  };
}

async function logoControl(
  bin: string,
  home: string,
  pageWait: typeof withChromiumPage,
) {
  const stage = mkdtempSync(join(tmpdir(), "dui-logo-"));
  const project = join(stage, "project");
  mkdirSync(project);
  const source = `import { needsReview } from 'outside-policy';

export default function Access({ record }: { record: object | null }) {
  const needsPrompt = record !== null && !needsReview(record);
  return <main><p>Logo</p>{needsPrompt ? <p>Review profile</p> : <form><label>Email address<input type="email" /></label><button type="submit">Continue</button></form>}</main>;
}
`;
  const sourcePath = join(project, "Access.tsx");
  writeFileSync(sourcePath, source);
  const sourceSha = sha256(source);
  const learned = await mapProject(bin, project, join(stage, "learn-home"));
  const shape = readModel(learned.archive);
  if (!shape.recordId || !shape.screenId) throw Error(`logo project has no record slot: ${JSON.stringify(shape)}`);
  writeFileSync(join(project, "inputs.json"), JSON.stringify({
    defaultState: "nullRecord",
    states: { nullRecord: { slots: { [shape.recordId]: null } } },
  }));
  writeFileSync(join(project, "dui.json"), JSON.stringify({ sourceInputs: "inputs.json" }));
  const mapped = await mapProject(bin, project, join(stage, "home"));
  const opened = startOpen(bin, mapped.archive, join(stage, "open-home"));
  const base = await opened.url;
  try {
    return await pageWait(async (page) => {
      const widths = [];
      for (const viewport of viewports) {
        await openAndProbe(page, base, shape.screenId!, "nullRecord", viewport.width, viewport.height);
        const initialWait = await waitProbe(
          page,
          (probe) =>
            probe.text.includes("Logo") &&
            !probe.text.includes("Logo marked") &&
            probe.email &&
            probe.submit === "Continue" &&
            !probe.review,
          15_000,
        );
        const initial = initialWait.probe ?? {
          text: "",
          placeholders: [],
          email: false,
          emailType: null,
          submit: null,
          submitType: null,
          logoAlt: null,
          review: false,
          cards: 0,
        };
        const initialShot = await shoot(page.call, join(outDir, `logo-${viewport.name}-initial.png`));
        const logoNext = source.replace(">Logo</p>", ">Logo marked</p>");
        const logoStarted = performance.now();
        writeFileSync(sourcePath, logoNext);
        const logoWait = await waitProbe(
          page,
          (probe) => probe.text.includes("Logo marked") && probe.submit === "Continue" && probe.email && !probe.review,
          8_000,
        );
        const logoShot = await shoot(page.call, join(outDir, `logo-${viewport.name}-logo.png`));
        const controlNext = logoNext.replace(">Continue</button>", ">Continue control</button>");
        const controlStarted = performance.now();
        writeFileSync(sourcePath, controlNext);
        const controlWait = await waitProbe(
          page,
          (probe) =>
            probe.text.includes("Logo marked") &&
            probe.submit === "Continue control" &&
            probe.email &&
            !probe.review,
          8_000,
        );
        const controlShot = await shoot(page.call, join(outDir, `logo-${viewport.name}-control.png`));
        writeFileSync(sourcePath, source);
        widths.push({
          ...viewport,
          initial: { probe: initial, image: initialShot },
          logo: {
            marker: "Logo marked",
            separateFromBranch: true,
            status: logoWait.observed ? "reflected" : "missed",
            ms: logoWait.observed ? Number((performance.now() - logoStarted).toFixed(1)) : null,
            probe: logoWait.probe ?? null,
            image: logoShot,
          },
          control: {
            marker: "Continue control",
            insideBranch: true,
            status: controlWait.observed ? "reflected" : "missed",
            ms: controlWait.observed ? Number((performance.now() - controlStarted).toFixed(1)) : null,
            probe: controlWait.probe ?? null,
            image: controlShot,
          },
        });
      }
      return {
        sourceSha256: sourceSha,
        differsFromPublicFixture: sourceSha !== EXPECTED_SHA,
        note: "The logo is a static paragraph outside the ternary. An img is not in the mounted tag set, so its alt cannot be observed. This file is not the public SHA fixture.",
        model: shape,
        widths,
      };
    });
  } finally {
    opened.child.kill("SIGTERM");
    rmSync(stage, { recursive: true, force: true });
  }
}

async function runBinary(label: "before" | "after", bin: string, fixture: Buffer) {
  const stage = mkdtempSync(join(tmpdir(), `dui-${label}-`));
  const unknownProject = join(stage, "unknown");
  const nullProject = join(stage, "null");
  mkdirSync(unknownProject);
  mkdirSync(nullProject);
  writeFileSync(join(unknownProject, "Access.tsx"), fixture);
  writeFileSync(join(nullProject, "Access.tsx"), fixture);
  const unknownMap = await mapProject(bin, unknownProject, join(stage, "unknown-home"));
  const unknownModel = readModel(unknownMap.archive);
  if (!unknownModel.recordId || !unknownModel.screenId) {
    throw Error(`${label} model missing ids ${JSON.stringify(unknownModel)}`);
  }
  writeFileSync(join(nullProject, "inputs.json"), JSON.stringify({
    defaultState: "nullRecord",
    states: { nullRecord: { slots: { [unknownModel.recordId]: null } } },
  }));
  writeFileSync(join(nullProject, "dui.json"), JSON.stringify({ sourceInputs: "inputs.json" }));
  const nullMap = await mapProject(bin, nullProject, join(stage, "null-home"));
  const nullModel = readModel(nullMap.archive);
  const unknownOpen = startOpen(bin, unknownMap.archive, join(stage, "unknown-open"));
  const nullOpen = startOpen(bin, nullMap.archive, join(stage, "null-open"));
  const unknownUrl = await unknownOpen.url;
  const nullUrl = await nullOpen.url;
  try {
    const viewed = await withChromiumPage(async (page) => {
      const unknown = await staticCase(page, unknownUrl, unknownModel.screenId!, null, label, "unknown");
      const explicit = await staticCase(page, nullUrl, nullModel.screenId!, "nullRecord", label, "null");
      let saves: unknown = null;
      if (label === "after") {
        const loops = [];
        const sourcePath = join(nullProject, "Access.tsx");
        for (const viewport of viewports) {
          writeFileSync(sourcePath, fixture);
          await openAndProbe(page, nullUrl, nullModel.screenId!, "nullRecord", viewport.width, viewport.height);
          const reset = await waitProbe(
            page,
            (probe) => probe.email && probe.submit === "Continue" && !probe.review && !probe.placeholders.some((item) => item.includes("needsPrompt")),
            15_000,
          );
          if (!reset.observed || !reset.probe) {
            loops.push({
              ...viewport,
              ready: false,
              reset,
              samples: [],
              note: "reset to the public fixture was not mounted; samples not counted",
            });
            continue;
          }
          loops.push({
            ...viewport,
            ...(await saveLoop(page, nullUrl, nullModel.screenId!, sourcePath, fixture.toString("utf8"), viewport)),
          });
        }
        saves = loops;
      }
      return { unknown, explicit, saves };
    });
    return {
      binary: bin,
      fixtureSha256: sha256(fixture),
      unknown: { archive: unknownMap.archive, model: unknownModel, mapStderr: unknownMap.stderr, ...viewed.unknown },
      explicitNull: { archive: nullMap.archive, model: nullModel, mapStderr: nullMap.stderr, ...viewed.explicit },
      saves: viewed.saves,
      openStderr: { unknown: unknownOpen.stderr().slice(-2000), null: nullOpen.stderr().slice(-2000) },
    };
  } finally {
    unknownOpen.child.kill("SIGTERM");
    nullOpen.child.kill("SIGTERM");
    rmSync(stage, { recursive: true, force: true });
  }
}

const fixture = readFileSync(fixturePath);
const fixtureSha = sha256(fixture);
if (fixtureSha !== EXPECTED_SHA) throw Error(`fixture sha ${fixtureSha}`);
mkdirSync(outDir, { recursive: true });
const before = await runBinary("before", beforeBin, fixture);
const after = await runBinary("after", afterBin, fixture);
const logo = await logoControl(afterBin, join(outDir, "logo-home"), withChromiumPage);
const result = {
  measuredAt: new Date().toISOString(),
  host: "bx_uvqn28uh",
  publicFixtureSha256: fixtureSha,
  implementation: "e96246b63827bc9a20ba26b9cbb1c2369f4227b1",
  parent: "b731d5005c7aeb3e1977829a0485a5470d98fcb3",
  viewports,
  rule: "A save counts only when the mounted card shows that marker. Misses stay in the sample list.",
  before,
  after,
  logoControl: logo,
};
writeFileSync(join(outDir, "results.json"), JSON.stringify(result, null, 2));
console.log(JSON.stringify({
  outDir,
  beforeUnknown: before.unknown.views.map((view) => view.verdict),
  beforeNull: before.explicitNull.views.map((view) => view.verdict),
  afterUnknown: after.unknown.views.map((view) => view.verdict),
  afterNull: after.explicitNull.views.map((view) => view.verdict),
  saves: after.saves,
  logo: logo.widths.map((width) => ({ logo: width.logo.status, control: width.control.status })),
}));
