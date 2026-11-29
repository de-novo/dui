// Map the SwiftUI fixture with `dui map` on macOS with Xcode and check every rule's declarations.
// Rules: docs/en/roadmap.md#swiftui-screen-discovery.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { decodeOverview } from "../apps/canvas/src/data/overview.ts";

const root = resolve(import.meta.dirname, "..");
const binary = process.env.DUI_BIN || join(root, "target/debug/dui");
const fixture = join(root, "fixtures/swiftui-map");
const home = mkdtempSync(join(tmpdir(), "dui-swift-map-"));

type Node = {
  id: string;
  label: string;
  nativeSource: {
    name: string;
    source: string;
    line: number;
    dynamic?: boolean;
    condition?: string;
  };
};

type Edge = {
  source: string;
  target: string;
  kind: string;
  navigationKind: string;
  provenance: string;
  evidence: { source: string; line: number; call: string; condition?: string }[];
};

type UnresolvedRelation = {
  from?: string;
  source: string;
  line: number;
  reason: string;
  call: string;
};

try {
  const run = JSON.parse(
    execFileSync(binary, ["map", fixture], {
      encoding: "utf8",
      env: { ...process.env, HOME: home },
      maxBuffer: 16 * 1024 * 1024,
      timeout: 30 * 60 * 1000,
    }),
  );
  assert.deepEqual(run.coverage, {
    planned: 0,
    captured: 0,
    verified: 0,
    capturedRenderable: 0,
    attempted: 0,
    renderable: 0,
    unrenderable: 0,
  });
  const graph = JSON.parse(readFileSync(join(run.output, "graph.json"), "utf8"));
  const screens = (graph.nodes as Node[])
    .map(({ label, nativeSource: n }) =>
      [label, n.source, n.line, n.dynamic ? `dynamic: ${n.condition}` : "static"].join(" "),
    )
    .sort();
  const file = "Sources/SwiftUIMapFixture";
  assert.deepEqual(screens, [
    `SwiftUIMapFixture/Flows.swift#DoneView ${file}/Flows.swift 43 dynamic: finished`,
    `SwiftUIMapFixture/Flows.swift#IntroView ${file}/Flows.swift 39 dynamic: !(finished)`,
    `SwiftUIMapFixture/HomeView.swift#HomeView ${file}/HomeView.swift 5 static`,
    `SwiftUIMapFixture/LegacyViewController.swift#LegacyViewController ${file}/LegacyViewController.swift 5 static`,
    `SwiftUIMapFixture/RootView.swift#RootView ${file}/RootView.swift 3 static`,
    `SwiftUIMapFixture/Screens.swift#ComposeView ${file}/Screens.swift 16 static`,
    `SwiftUIMapFixture/Screens.swift#DetailView ${file}/Screens.swift 3 static`,
    `SwiftUIMapFixture/Screens.swift#HelpView ${file}/Screens.swift 46 static`,
    `SwiftUIMapFixture/Screens.swift#HostedView ${file}/Screens.swift 40 static`,
    `SwiftUIMapFixture/Screens.swift#ItemView ${file}/Screens.swift 11 static`,
    `SwiftUIMapFixture/Screens.swift#LoginView ${file}/Screens.swift 24 dynamic: !(signedIn)`,
    `SwiftUIMapFixture/Screens.swift#ProfileView ${file}/Screens.swift 7 static`,
    `SwiftUIMapFixture/Screens.swift#SettingsView ${file}/Screens.swift 28 static`,
    `SwiftUIMapFixture/Screens.swift#WelcomeView ${file}/Screens.swift 20 dynamic: signedIn`,
  ]);
  assert.deepEqual(run.screenDiscovery.limitations, [
    `${file}/HomeView.swift:23: destination is type-erased with AnyView.`,
    `${file}/HomeView.swift:51: destination is returned by \`FactoryView.make\`, whose result type the index does not record.`,
  ]);
  assert.equal(run.screenDiscovery.kind, "native-source");

  const nameById = new Map(
    (graph.nodes as Node[]).map((node) => [node.id, node.nativeSource.name]),
  );
  const edges = (graph.edges as Edge[])
    .map((edge) => {
      assert.equal(edge.kind, "linksTo");
      assert.equal(edge.provenance, "extracted");
      const ev = edge.evidence[0]!;
      return [
        `${nameById.get(edge.source)}->${nameById.get(edge.target)}`,
        edge.navigationKind,
        `${ev.source}:${ev.line}`,
        ev.condition ?? "unconditional",
      ].join(" ");
    })
    .sort();
  assert.deepEqual(edges, [
    `HomeView->ComposeView present ${file}/HomeView.swift:31 unconditional`,
    `HomeView->DetailView link ${file}/HomeView.swift:13 unconditional`,
    `HomeView->HelpView present ${file}/HomeView.swift:44 unconditional`,
    `HomeView->ItemView navigate ${file}/HomeView.swift:28 unconditional`,
    `HomeView->LoginView present ${file}/HomeView.swift:37 !(signedIn)`,
    `HomeView->ProfileView link ${file}/HomeView.swift:16 unconditional`,
    `HomeView->WelcomeView present ${file}/HomeView.swift:37 signedIn`,
    `LegacyViewController->HostedView present ${file}/LegacyViewController.swift:7 unconditional`,
    `RootView->HomeView link ${file}/RootView.swift:6 unconditional`,
    `RootView->SettingsView link ${file}/RootView.swift:9 unconditional`,
  ]);
  assert.equal(run.screenDiscovery.resolvedRelations, edges.length);
  const unresolved = (run.screenDiscovery.unresolvedRelations as UnresolvedRelation[])
    .map((u) => `${nameById.get(u.from ?? "")}:${u.source}:${u.line}:${u.reason}`)
    .sort();
  assert.deepEqual(unresolved, [
    `HomeView:${file}/HomeView.swift:23:type-erased-destination`,
    `HomeView:${file}/HomeView.swift:51:opaque-destination`,
  ]);
  const overview = decodeOverview(graph);
  assert.equal(overview.screens.length, screens.length);
  assert.equal(overview.links.length, edges.length);
  console.log(
    `SwiftUI map: ${screens.length} declarations, ${edges.length} source-proven edges, ${unresolved.length} unresolved relations, 2 stated limitations, zero captures.`,
  );
} finally {
  rmSync(home, { recursive: true, force: true });
}
