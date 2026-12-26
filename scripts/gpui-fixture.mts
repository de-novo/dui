import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { setTimeout as pause } from "node:timers/promises";
import type { ChromiumPage } from "./chromium-page.mts";

export type ModelNode = {
  id: string;
  kind: string;
  tag?: string;
  subject?: string;
  props?: Record<string, { kind: string; value?: unknown }>;
  parts?: { kind: string; value?: unknown }[];
  children?: ModelNode[];
};

export function nodes(root: ModelNode, tag?: string): ModelNode[] {
  const children = (root.children ?? []).flatMap((child) => nodes(child, tag));
  return !tag || root.tag === tag ? [root, ...children] : children;
}

export function attr(node: ModelNode, name: string) {
  const prop = node.props?.[name];
  return prop?.kind === "literal" ? String(prop.value) : null;
}

export function text(node?: ModelNode): string {
  if (!node) return "";
  if (node.kind === "text") {
    return (
      node.parts
        ?.map((part) => {
          assert.equal(part.kind, "literal");
          return part.value;
        })
        .join("") ?? ""
    );
  }
  return node.children?.map(text).join("") ?? "";
}

type Expanded = {
  components: { id: string; root: ModelNode }[];
};
type Picture = {
  model: Expanded;
  execution: {
    status: string;
    reason?: string;
    verification?: { reason?: string };
    modelRevision: number;
  };
};

// A normal archive paints once. Test saves against the viewer's live model API,
// without reporting those measurements as canvas repaint latency.
export async function openFixture(
  page: ChromiumPage,
  url: string,
  screen: string,
  width: number,
  height: number,
) {
  const params = new URLSearchParams({ screen, width: String(width), height: String(height) });
  await page.call("Emulation.setDeviceMetricsOverride", {
    width,
    height,
    deviceScaleFactor: 1,
    mobile: width < 600,
  });
  await page.call("Page.navigate", { url: url + "/?" + params });
  const deadline = Date.now() + 30_000;
  let run: string;
  for (;;) {
    const reply = await page.call("Runtime.evaluate", {
      expression: 'JSON.parse(document.documentElement?.dataset.duiGpui || "{}")',
      returnByValue: true,
    });
    assert.ok(!reply.exceptionDetails, JSON.stringify(reply.exceptionDetails));
    const state = (
      reply.result as {
        value: {
          renderer?: string;
          ready?: boolean;
          error?: string;
          painted: number;
          inView?: string[];
          activeProject: string;
        };
      }
    ).value;
    if (state.error) throw Error(state.error);
    if (
      state.ready &&
      state.renderer === "gpui" &&
      state.painted > 0 &&
      state.inView?.includes(screen)
    ) {
      run = state.activeProject;
      assert.ok(run);
      break;
    }
    assert.ok(Date.now() < deadline, `GPUI did not paint ${screen}: ${JSON.stringify(state)}`);
    await pause(50);
  }

  const api = url + "/api/source-model?run=" + encodeURIComponent(run);
  let last = -1;
  return async (marker: string, timeout = 10_000) => {
    const signal = AbortSignal.timeout(timeout);
    const get = async (address: string) => {
      const response = await fetch(address, { signal }).catch((error) => {
        if (signal.aborted)
          throw new Error(`Missing ${marker} in ${screen} after revision ${last}`, {
            cause: error,
          });
        throw error;
      });
      assert.ok(response.ok, `source model: HTTP ${response.status}`);
      return response.json();
    };
    for (;;) {
      const snapshot = (await get(api)) as {
        revision: number;
        watch: { status: string };
        model: { screens: { id: string; component: string; route?: string }[] };
      };
      const target = snapshot.model.screens.find((s) => s.id === screen);
      assert.ok(target, screen);
      if (snapshot.watch.status === "ready" && snapshot.revision > last) {
        const query = new URLSearchParams({
          execute: "1",
          component: target.component,
          width: String(width),
          height: String(height),
          revision: String(snapshot.revision),
        });
        if (target.route) query.set("route", target.route);
        const { model, execution } = (await get(api + "&" + query)) as Picture;
        if (execution.status !== "pending" && execution.status !== "stale") {
          assert.equal(execution.modelRevision, snapshot.revision);
          const root = model?.components.find((c) => c.id === target.component)?.root;
          assert.ok(root, JSON.stringify(execution));
          last = snapshot.revision;
          if (nodes(root).some((node) => node.kind === "text" && text(node).trim() === marker))
            return { model, root, execution };
        }
      }
      assert.ok(!signal.aborted, `Missing ${marker} in ${screen} after revision ${last}`);
      await pause(30);
    }
  };
}

export function layoutBoxes(
  binary: string,
  stage: string,
  model: Expanded,
  width: number,
  height: number,
) {
  assert.equal(model.components.length, 1, "expected one expanded component");
  const input = join(stage, "expanded.json");
  const output = join(stage, "boxes.json");
  writeFileSync(input, JSON.stringify(model));
  execFileSync(
    binary,
    [
      "layout-boxes",
      input,
      "--component",
      model.components[0].id,
      "--width",
      String(width),
      "--height",
      String(height),
      "--out",
      output,
      "--tree-out",
      join(stage, "tree.json"),
    ],
    { env: { ...process.env, HOME: join(stage, "home") } },
  );
  return JSON.parse(readFileSync(output, "utf8")) as {
    id: string;
    visible: boolean;
    unresolved: string[];
    textLines: { text: string }[];
    x: number;
    y: number;
    width: number;
    height: number;
  }[];
}

export function sectionCard(root: ModelNode) {
  const placeholders = (node: ModelNode) => nodes(node).filter((n) => n.kind === "placeholder");
  const sections = nodes(root, "section").map((section) => ({
    caseId: attr(section, "data-case"),
    title: text(nodes(section, "h1")[0]),
    detail: text(nodes(section, "p")[0]),
    buttons: nodes(section, "button").map((button) => ({
      type: attr(button, "type"),
      text: text(button),
    })),
    placeholders: placeholders(section).length,
    unresolved: placeholders(section).map((n) => n.subject),
  }));
  return { text: text(root), sections, placeholders: placeholders(root).length };
}
