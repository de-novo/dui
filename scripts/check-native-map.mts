import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync, realpathSync } from "node:fs";
import { homedir } from "node:os";
import { basename, join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { decodeOverview } from "../apps/canvas/src/data/overview.ts";
import { verifyAttachedRecordings } from "./check-native-map-recordings.mts";
import { verifyNativeMapViewer } from "./check-native-map-viewer.mts";

const binary = process.env.DUI_BIN || resolve(import.meta.dirname, "../target/debug/dui");

type RouteNode = {
  id: string;
  label: string;
  nativeSource: { source: string; name: string; line: number };
};

type EdgeEvidence = {
  source: string;
  line: number;
  call: string;
  navigationKind: string;
  target: string;
};

type GraphEdge = {
  source: string;
  target: string;
  kind: string;
  origin: string;
  provenance: string;
  navigationKind: string;
  location: { file: string; line: number };
  selector: string;
  evidence: EdgeEvidence[];
};

type UnresolvedRelation = {
  from?: string;
  source: string;
  line: number;
  call: string;
  reason: string;
  detail: string;
};

// Lower bounds from the manual source audit in #424 (never total expectations).
const transitionLowerBounds: Record<string, number> = {
  navigation: 3,
  expo: 5,
  flutter: 13,
};

// Compare the three pinned upstream examples with their own declaration forms.
// The runtime adapters never use these fixture conventions or expected screen counts.
function upstreamDeclarations(sample: string, project: string, nodes: RouteNode[]) {
  if (sample === "expo") {
    const files = readdirSync(join(project, "app"), { recursive: true, encoding: "utf8" }).filter(
      (name) =>
        name.endsWith(".tsx") && !name.endsWith(".web.tsx") && basename(name) !== "_layout.tsx",
    );
    assert.deepEqual(
      nodes.map((n) => n.nativeSource.source).sort(),
      files.map((f) => "app/" + f).sort(),
    );
  } else if (sample === "navigation") {
    const files = readdirSync(join(project, "src"), { recursive: true, encoding: "utf8" }).filter(
      (f) => f.endsWith(".tsx"),
    );
    const expected: string[] = [];
    for (const file of files) {
      const source = readFileSync(join(project, "src", file), "utf8");
      for (const match of source.matchAll(
        /(?:^\s*(\w+): createNativeStackScreen\(|<\w+\.Screen\s+name="([^"]+)")/gm,
      )) {
        expected.push("src/" + file + "#" + (match[1] ?? match[2]));
      }
    }
    assert.deepEqual(
      nodes.map((n) => n.nativeSource.source + "#" + n.nativeSource.name).sort(),
      expected.sort(),
    );
  } else {
    const source = readFileSync(join(project, "lib/routing/router.dart"), "utf8").split(/\r?\n/);
    const lines = source.flatMap((line, i) => (/^\s*GoRoute\(/.test(line) ? [i + 1] : []));
    assert.deepEqual(
      nodes.map((n) => n.nativeSource.line).sort((a, b) => a - b),
      lines,
    );
  }
}

const samples = ["navigation", "expo", "flutter"];
const rawArgs = process.argv.slice(2);
const noBrowser = rawArgs.includes("--no-browser");
const projects = rawArgs.filter((arg) => arg !== "--no-browser");
assert.equal(projects.length, samples.length, "Pass T3 Code, Orca and Compass app directories");
for (const [index, arg] of projects.entries()) {
  const sample = samples[index]!;
  const project = realpathSync(arg);
  const report = JSON.parse(execFileSync(binary, ["map", project], { encoding: "utf8" }));
  const graph = JSON.parse(readFileSync(join(report.output, "graph.json"), "utf8"));
  upstreamDeclarations(sample, project, graph.nodes);
  assert.equal(report.screenDiscovery.kind, "native-source");
  assert.equal(graph.nodes.length, report.screenDiscovery.declared);
  assert(graph.nodes.length > 0, JSON.stringify(report.screenDiscovery));
  assert.deepEqual(report.cells, []);
  assert.equal(report.coverage.attempted, 0);
  assert.equal(report.coverage.verified, 0);

  const nodeIds = new Set((graph.nodes as RouteNode[]).map((node) => node.id));
  assert.equal(nodeIds.size, graph.nodes.length);

  const edges = graph.edges as GraphEdge[];
  const unresolved = report.screenDiscovery.unresolvedRelations as UnresolvedRelation[];
  assert(Array.isArray(edges), "Expected graph.edges array");
  assert(Array.isArray(unresolved), "Expected screenDiscovery.unresolvedRelations array");
  assert.equal(edges.length, report.screenDiscovery.resolvedRelations);
  assert(
    edges.length >= transitionLowerBounds[sample]!,
    `Expected at least ${transitionLowerBounds[sample]} directed edges in ${sample}, got ${edges.length}`,
  );
  const seenPairs = new Set<string>();
  const lineCache = new Map<string, string[]>();
  const lineAt = (relFile: string, line: number) => {
    let lines = lineCache.get(relFile);
    if (!lines) {
      lines = readFileSync(join(project, relFile), "utf8").split(/\r?\n/);
      lineCache.set(relFile, lines);
    }
    return lines[line - 1]?.trim();
  };
  for (const edge of edges) {
    assert.equal(edge.kind, "linksTo");
    assert.equal(edge.provenance, "extracted");
    assert(nodeIds.has(edge.source), `Edge source missing from nodes: ${edge.source}`);
    assert(nodeIds.has(edge.target), `Edge target missing from nodes: ${edge.target}`);
    const pairKey = `${edge.source}->${edge.target}`;
    assert(!seenPairs.has(pairKey), `Duplicate directed edge ${pairKey}`);
    seenPairs.add(pairKey);
    assert(edge.evidence.length > 0, `Edge lacks evidence: ${JSON.stringify(edge)}`);
    assert(lineAt(edge.location.file, edge.location.line), JSON.stringify(edge.location));
    for (const ev of edge.evidence) {
      assert(ev.call.length > 0 && ev.target.length > 0, JSON.stringify(ev));
      assert(lineAt(ev.source, ev.line), JSON.stringify(ev));
    }
  }
  for (const item of unresolved) {
    assert(item.reason.length > 0 && item.detail.length > 0, JSON.stringify(item));
    if (item.from !== undefined) assert(nodeIds.has(item.from), JSON.stringify(item));
    assert(lineAt(item.source, item.line), JSON.stringify(item));
  }
  const overview = decodeOverview(graph);
  assert.equal(overview.screens.length, graph.nodes.length);
  assert.equal(overview.links.length, edges.length);

  const db = new DatabaseSync(join(homedir(), ".dui", "dui.db"), { readOnly: true });
  try {
    const rows = db
      .prepare(
        "SELECT s.id, s.path, s.origin_json FROM screens s JOIN run_screens rs ON s.id = rs.screen_id WHERE rs.run_id = ?",
      )
      .all(report.snapshot.id);
    const byId = new Map(rows.map((row) => [row.id, row]));
    assert.equal(byId.size, graph.nodes.length);
    for (const node of graph.nodes) {
      const row = byId.get(node.id);
      assert(row);
      assert.equal(row.path, node.label);
      assert.deepEqual(JSON.parse(String(row.origin_json)), {
        kind: "native",
        ...node.nativeSource,
      });
      assert(lineAt(node.nativeSource.source, node.nativeSource.line), JSON.stringify(node));
    }
    const edgeRows = db
      .prepare("SELECT from_json, to_json, source, selector FROM edges WHERE run_id = ?")
      .all(report.snapshot.id);
    assert.equal(edgeRows.length, edges.length);
  } finally {
    db.close();
  }
  if (!noBrowser) {
    await verifyNativeMapViewer(report.output);
    if (sample === "expo") await verifyAttachedRecordings(report.output);
  }
  console.log(
    `Verified ${graph.nodes.length} declared screens, ${edges.length} source-proven edges, ${unresolved.length} unresolved relations, and zero native captures in ${project}`,
  );
}
