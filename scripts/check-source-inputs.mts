// Explicit source-input fixtures travel through `dui map --entry`, the immutable archive and the
// source-model API of `dui open`, which follows a hot source patch. No browser starts.
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { startDuiOpen, type DuiOpenServer } from "./dui-open.mts";

type HotModel = {
  status?: string;
  revision: number;
  watch?: { status?: string; reason?: string | null };
  model?: unknown;
  patch?: unknown;
};

async function waitForHotModel(
  api: string,
  marker?: string,
  afterRevision = -1,
): Promise<HotModel> {
  const start = performance.now();
  let last = "";
  for (;;) {
    const hot = (await (await fetch(api)).json()) as HotModel;
    last = JSON.stringify(hot);
    const published =
      hot.status === "ok" && hot.watch?.status === "ready" && hot.revision > afterRevision;
    if (published && (marker === undefined || last.includes(marker))) return hot;
    if (performance.now() - start > 30_000) {
      throw Error(
        `source-model API was not updated${marker ? ` with ${marker}` : ""}: ${last.slice(0, 500)}`,
      );
    }
    await new Promise((resolve) => setTimeout(resolve, 40));
  }
}

const root = resolve(import.meta.dirname, "..");
const binary = resolve(process.env.DUI_BIN ?? join(root, "target/debug/dui"));
const stage = mkdtempSync(join(tmpdir(), "dui-source-inputs-"));
const project = join(stage, "project");
const home = join(stage, "home");
cpSync(join(root, "fixtures/source-model"), project, { recursive: true });

const scopeFixture = `
import {createContext,useContext,useState} from "react";
import {createStore,useStore} from "zustand";
const Mode=createContext(null);
function Frame({name,children}) {
  const [store]=useState(()=>createStore()(()=>({name})));
  return <Mode.Provider value={store}>{children}</Mode.Provider>;
}
function Reader() {
  const mode=useStore(useContext(Mode), s=>s.name);
  return <strong>{mode}</strong>;
}
declare function usePanelInputs(): {tone:string,badge:string,children:string};
declare function usePanelOverrides(): {tone:string};
function Panel({tone,badge,footer,children}){
  return <section><p>{tone}</p><p>{badge}</p><p>{footer}</p>{children}</section>;
}
function SourcePanel(){
  const data=usePanelInputs();
  const overrides=usePanelOverrides();
  return <Panel tone="initial-tone" badge="initial-badge" {...data} {...overrides} footer="final-footer"><span>Authored child</span></Panel>;
}
export function ScopeProbe(){
  return <Frame name="outer-scope"><Reader/><Frame name="inner-scope"><Reader/></Frame><Reader/><SourcePanel/></Frame>;
}`;
writeFileSync(join(project, "src/ScopeProbe.tsx"), scopeFixture);
const ordersSource = join(project, "src/Orders.tsx");
writeFileSync(
  ordersSource,
  'import {ScopeProbe} from "./ScopeProbe";\n' +
    readFileSync(ordersSource, "utf8").replace("</main>", "<ScopeProbe/></main>"),
);
const inputs = {
  defaultState: "populated",
  states: {
    populated: {
      slots: {
        "src/ScopeProbe.tsx#SourcePanel.data": {
          tone: "earlier-record-tone",
          footer: "supplied-footer",
          children: "supplied-child",
        },
        "src/ScopeProbe.tsx#SourcePanel.overrides": { tone: "supplied-tone" },
        "src/Orders.tsx#Orders.orders": [
          { id: "o1", title: "Fixture order", status: "open", total: 42 },
        ],
      },
    },
    empty: {
      slots: {
        "src/Orders.tsx#Orders.orders": [],
        "src/ScopeProbe.tsx#SourcePanel.overrides": false,
        "src/ScopeProbe.tsx#Reader.mode": "explicit-scope",
      },
    },
  },
};
writeFileSync(join(project, "inputs.json"), JSON.stringify(inputs, null, 2));
writeFileSync(join(project, "dui.json"), JSON.stringify({ sourceInputs: "inputs.json" }));

const env = { ...process.env, HOME: home, DUI_CHROMIUM: "/absent" };
const mapped = JSON.parse(
  execFileSync(binary, ["map", project, "--entry", "src/App.tsx"], {
    env,
    encoding: "utf8",
  }),
) as { output: string };
const archive = mapped.output;
const graph = JSON.parse(readFileSync(join(archive, "graph.json"), "utf8")) as {
  sourceInputs?: string;
};
const report = JSON.parse(readFileSync(join(archive, "report.json"), "utf8")) as {
  sourceInputs?: string;
};
assert.equal(graph.sourceInputs, "source-inputs.json");
assert.equal(report.sourceInputs, "source-inputs.json");
const archivedInputs = JSON.parse(readFileSync(join(archive, "source-inputs.json"), "utf8"));
assert.deepEqual(archivedInputs.states.populated.slots, inputs.states.populated.slots);
const inputDigest = () =>
  createHash("sha256")
    .update(readFileSync(join(archive, "source-inputs.json")))
    .digest("hex");
const immutableDigest = inputDigest();

const badProject = join(stage, "bad-project");
cpSync(project, badProject, { recursive: true });
writeFileSync(
  join(badProject, "inputs.json"),
  JSON.stringify({
    states: { populated: { slots: { "missing#Nope.value": 1 } } },
  }),
);
const bad = spawnSync(binary, ["map", badProject, "--entry", "src/App.tsx"], {
  env: { ...env, HOME: join(stage, "bad-home") },
  encoding: "utf8",
});
assert.equal(bad.status, 2);
assert.match(bad.stderr + bad.stdout, /slot keys do not exist/);

let server: DuiOpenServer | undefined;
try {
  server = await startDuiOpen(binary, archive, env);
  const runs = (await (await fetch(`${server.url}/archive/runs.json`)).json()) as {
    key: string;
  }[];
  assert.ok(runs[0]?.key, "run key");
  const api = `${server.url}/api/source-model?run=${encodeURIComponent(runs[0].key)}`;
  const baseline = await waitForHotModel(api);
  writeFileSync(
    join(project, "src/ScopeProbe.tsx"),
    scopeFixture.replace("inner-scope", "inner-updated"),
  );
  await waitForHotModel(api, "inner-updated", baseline.revision);
  const beforeHot = readFileSync(ordersSource, "utf8");
  writeFileSync(ordersSource, beforeHot.replace(">Orders</h1>", ">Orders hot input</h1>"));
  const updated = await waitForHotModel(api, "Orders hot input", baseline.revision);
  assert.match(JSON.stringify(updated), /inner-updated/);
  assert.equal(inputDigest(), immutableDigest, "hot reload must not rewrite archived inputs");
  console.log(JSON.stringify({ ok: true, archiveInputs: true, hotFixtureRetained: true }));
} finally {
  server?.stop();
  rmSync(stage, { recursive: true, force: true });
}
