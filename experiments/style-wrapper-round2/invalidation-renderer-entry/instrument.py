#!/usr/bin/env python3
"""Research-only patch for a disposable dui checkout.

Wraps the concrete DOM model renderer at entry, return, and error. The record
keeps the mounted card instance id that the caller passes in. A shared
component id is not used as that identity. This file does not edit a donor
checkout or the product worktree.
"""

from pathlib import Path
import sys

BLOCKED = (
    "/home/user/dui",
    "/home/user/astro-paper",
    "/home/user/h3-invalidation-paired",
    "/home/user/h3-invalidation-workloads",
)

TYPE_OLD = """  /** Resolve a content-addressed archive asset for same-run font bytes. */
  assetUrl?: (asset: string) => string;
};
"""

TYPE_NEW = """  /** Resolve a content-addressed archive asset for same-run font bytes. */
  assetUrl?: (asset: string) => string;
  /** Mounted card instance. Research scratch only. Not a component id. */
  cardInstance?: string;
};
"""

FACTORY_OLD = """/** The v0.3.0 approximate renderer: TypeScript/DOM, model-only, and replaceable. */
export function createDomModelRenderer(): SourceModelRenderer {
  return { render: renderDom };
}
"""

FACTORY_NEW = r'''const rendererModelStamps = new WeakMap<object, number>();
let rendererModelSerial = 0;
const rendererPreviousOutput = new Map<string, { outputStamp: string; modelStamp: number }>();

function rendererModelStamp(model: object): number {
  const existing = rendererModelStamps.get(model);
  if (existing !== undefined) return existing;
  rendererModelSerial += 1;
  rendererModelStamps.set(model, rendererModelSerial);
  return rendererModelSerial;
}

function rendererOutputStamp(markup: string): string {
  let hash = 2166136261;
  for (let i = 0; i < markup.length; i += 1) {
    hash ^= markup.charCodeAt(i);
    hash = Math.imul(hash, 16777619);
  }
  return (hash >>> 0).toString(16).padStart(8, "0");
}

function recordRendererInvocation(event: {
  seq: number;
  phase: "entry" | "return" | "error";
  instance: string;
  componentId: string;
  modelStamp: number;
  outputStamp?: string;
  stale?: boolean;
  error?: string;
}) {
  const sink = (
    globalThis as typeof globalThis & {
      __duiRendererInvocations?: Array<typeof event>;
    }
  ).__duiRendererInvocations;
  sink?.push(event);
}

function renderDomInstrumented(model: Model, componentId: string, context: ModelRenderContext = {}) {
  const instance = typeof context.cardInstance === "string" ? context.cardInstance : "";
  const seq = ((globalThis as typeof globalThis & { __duiRendererSeq?: number }).__duiRendererSeq ?? 0) + 1;
  (globalThis as typeof globalThis & { __duiRendererSeq?: number }).__duiRendererSeq = seq;
  const modelStamp = rendererModelStamp(model);
  recordRendererInvocation({ seq, phase: "entry", instance, componentId, modelStamp });
  try {
    const result = renderDom(model, componentId, context);
    const outputStamp = rendererOutputStamp(result.markup);
    const previous = instance ? rendererPreviousOutput.get(instance) : undefined;
    const stale = Boolean(
      instance && previous && previous.outputStamp === outputStamp && previous.modelStamp !== modelStamp,
    );
    if (instance) rendererPreviousOutput.set(instance, { outputStamp, modelStamp });
    recordRendererInvocation({
      seq,
      phase: "return",
      instance,
      componentId,
      modelStamp,
      outputStamp,
      stale,
    });
    return result;
  } catch (error) {
    recordRendererInvocation({
      seq,
      phase: "error",
      instance,
      componentId,
      modelStamp,
      error: error instanceof Error ? error.name : "unknown",
    });
    throw error;
  }
}

/** The v0.3.0 approximate renderer: TypeScript/DOM, model-only, and replaceable. */
export function createDomModelRenderer(): SourceModelRenderer {
  return { render: renderDomInstrumented };
}
'''

SIGNATURE_OLD = """  input?: SourceInputRenderContext,
): ModelRenderResult | undefined {"""

SIGNATURE_NEW = """  input?: SourceInputRenderContext,
  cardInstance?: string,
): ModelRenderResult | undefined {"""

CONTEXT_OLD = """        slotValues: input?.slotValues,
        expressionValues: input?.expressionValues,
      });"""

CONTEXT_NEW = """        slotValues: input?.slotValues,
        expressionValues: input?.expressionValues,
        cardInstance,
      });"""

DEPS = (
    (
        "[renderer, laneKey, componentId, width, height, colorScheme, assetUrl, input]",
        "[renderer, laneKey, componentId, width, height, colorScheme, assetUrl, input, cardInstance]",
    ),
    (
        "[renderer, model, componentId, width, height, colorScheme, assetUrl, input]",
        "[renderer, model, componentId, width, height, colorScheme, assetUrl, input, cardInstance]",
    ),
)

CAPTURE_OLD = """  const modelRender = useApproximateModelRender(
    modelRenderer,
    sourceModel,
    screen.component,
    modelWidth && modelWidth > 0 ? modelWidth : cardWidth && cardWidth > 0 ? cardWidth : 375,
    modelHeight ?? frameHeight,
    imageUrl,
    modelInput,
  );"""

CAPTURE_NEW = """  const modelRender = useApproximateModelRender(
    modelRenderer,
    sourceModel,
    screen.component,
    modelWidth && modelWidth > 0 ? modelWidth : cardWidth && cardWidth > 0 ? cardWidth : 375,
    modelHeight ?? frameHeight,
    imageUrl,
    modelInput,
    screen.id,
  );"""

MOBILE_OLD = """    const render = useApproximateModelRender(
      renderer,
      model,
      screen.component,
      width,
      height,
      imageUrl,
      input,
    );"""

MOBILE_NEW = """    const render = useApproximateModelRender(
      renderer,
      model,
      screen.component,
      width,
      height,
      imageUrl,
      input,
      screen.id,
    );"""


def replace_once(path: Path, old: str, new: str) -> None:
    text = path.read_text()
    count = text.count(old)
    if count != 1:
        raise SystemExit(f"{path}: expected one match, found {count}")
    path.write_text(text.replace(old, new, 1))


def is_blocked(text: str) -> bool:
    normal = text.rstrip("/")
    for blocked in BLOCKED:
        if normal == blocked or normal.startswith(blocked + "/"):
            return True
        if normal.endswith(blocked) or f"{blocked}/" in f"{normal}/":
            return True
    return False


def refuse(root: Path) -> None:
    raw = root.as_posix().rstrip("/")
    resolved = root.resolve()
    if is_blocked(raw) or is_blocked(resolved.as_posix()):
        raise SystemExit(f"refusing donor or historical checkout {raw}")
    frame = resolved / "apps/canvas/src/features/model/modelDocument.ts"
    if not frame.is_file():
        raise SystemExit(f"not a dui checkout: {resolved}")


def main() -> None:
    root = Path(sys.argv[1]).resolve()
    refuse(root)
    document = root / "apps/canvas/src/features/model/modelDocument.ts"
    frame = root / "apps/canvas/src/features/model/ApproximateModelFrame.tsx"
    capture = root / "apps/canvas/src/features/map/CaptureCard.tsx"
    mobile = root / "apps/canvas/src/features/map/MobileScreenDeck.tsx"
    replace_once(document, TYPE_OLD, TYPE_NEW)
    replace_once(document, FACTORY_OLD, FACTORY_NEW)
    replace_once(frame, SIGNATURE_OLD, SIGNATURE_NEW)
    replace_once(frame, CONTEXT_OLD, CONTEXT_NEW)
    deps_found = 0
    frame_text = frame.read_text()
    for old, new in DEPS:
        count = frame_text.count(old)
        if count == 0:
            continue
        if count != 1:
            raise SystemExit(f"{frame}: expected one deps match, found {count}")
        frame_text = frame_text.replace(old, new, 1)
        deps_found += 1
    if deps_found != 1:
        raise SystemExit(f"{frame}: expected one memo deps list, found {deps_found}")
    frame.write_text(frame_text)
    replace_once(capture, CAPTURE_OLD, CAPTURE_NEW)
    replace_once(mobile, MOBILE_OLD, MOBILE_NEW)
    print(f"renderer-entry instrumentation applied {root}")


if __name__ == "__main__":
    main()
