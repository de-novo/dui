import { createContext, useLayoutEffect, useMemo, useRef, useState } from "react";
import { mountPreview } from "./cardMount";
import { restoreElementScroll } from "../../../../../adapters/render-web/src/element-scroll.ts";
import type { Model, CardRenderResult, SourceModelRenderer } from "./modelDocument";
import type { SourceInputRenderContext } from "./sourceInputs";
import { measureModelAnchorCandidates, type ModelAnchorCandidate } from "../../model/linkAnchors";

/** Hides review-only unresolved count chrome without changing the inert model drawing. */
export const HideUnresolvedMarkersContext = createContext(false);

const modelFontStyles = new Map<string, { style: HTMLStyleElement; count: number }>();
const noNavigationNodeIds = new Set<string>();

function acquireModelFonts(css: string) {
  if (!css) return () => {};
  let entry = modelFontStyles.get(css);
  if (!entry) {
    const style = document.createElement("style");
    style.dataset.duiModelFonts = "";
    style.textContent = css;
    document.head.append(style);
    entry = { style, count: 0 };
    modelFontStyles.set(css, entry);
  }
  entry.count += 1;
  return () => {
    entry.count -= 1;
    if (entry.count === 0) {
      entry.style.remove();
      modelFontStyles.delete(css);
    }
  };
}

/** Render one component through the injected model renderer, rebuilding only when its inputs change. */
export function useApproximateModelRender(
  renderer: SourceModelRenderer | undefined,
  model: Model | undefined,
  componentId: string | undefined,
  width: number,
  height?: number,
  assetUrl?: (asset: string) => string,
  input?: SourceInputRenderContext,
): CardRenderResult | undefined {
  return useMemo(() => {
    if (!renderer || !model || !componentId) return undefined;
    try {
      const context = {
        width,
        height,
        assetUrl,
        slotValues: input?.slotValues,
        expressionValues: input?.expressionValues,
      };
      return renderer.renderCard
        ? renderer.renderCard(model, componentId, context)
        : renderer.render(model, componentId, context);
    } catch {
      return undefined;
    }
  }, [renderer, model, componentId, width, height, assetUrl, input]);
}

/** Mounts the renderer's inert markup in a shadow root. It cannot receive clicks or run code. */
export function ApproximateModelFrame({
  render,
  unresolvedLabel,
  showUnresolved = true,
  selected = false,
  navigationNodeIds = noNavigationNodeIds,
  onNavigationAnchors,
}: {
  render: CardRenderResult;
  unresolvedLabel?: string;
  /** Mobile cards have no caption, so they keep the compact unresolved pill in the frame. */
  showUnresolved?: boolean;
  selected?: boolean;
  navigationNodeIds?: ReadonlySet<string>;
  onNavigationAnchors?: (candidates: ModelAnchorCandidate[]) => void;
}) {
  const frame = useRef<HTMLDivElement>(null);
  const host = useRef<HTMLDivElement>(null);
  const [fitWidth, setFitWidth] = useState(0);
  useLayoutEffect(() => {
    const element = frame.current;
    if (!element) return;
    const measure = ([entry]: ResizeObserverEntry[]) => setFitWidth(entry?.contentRect.width ?? 0);
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  const mounted = useRef<Pick<CardRenderResult, "markup" | "scrollPositions"> | null>(null);
  const eager =
    selected ||
    Boolean(onNavigationAnchors || render.scrollPositions) ||
    render.viewport.height === undefined;
  useLayoutEffect(() => acquireModelFonts(render.fontCss), [render.fontCss]);
  useLayoutEffect(() => {
    const element = host.current;
    if (!element) return;
    (element as HTMLElement & { inert: boolean }).inert = true;
    if (
      mounted.current?.markup === render.markup &&
      mounted.current.scrollPositions === render.scrollPositions
    )
      return;
    const shadow = element.shadowRoot ?? element.attachShadow({ mode: "open" });
    const draw = () => {
      shadow.innerHTML = render.markup;
      mounted.current = { markup: render.markup, scrollPositions: render.scrollPositions };
      element.removeAttribute("aria-busy");
    };
    if (eager || shadow.hasChildNodes()) {
      draw();
      return;
    }
    element.setAttribute("aria-busy", "true");
    return mountPreview(draw);
  }, [render.markup, render.scrollPositions, eager]);
  useLayoutEffect(() => {
    const element = host.current;
    if (!element || (!onNavigationAnchors && !render.scrollPositions)) return;
    let cancelled = false;
    const measure = () => {
      if (cancelled || !element.shadowRoot) return;
      if (render.scrollPositions) {
        for (const target of element.shadowRoot.querySelectorAll<HTMLElement>(
          "[data-dui-scroll-index]",
        )) {
          const offset = render.scrollPositions[Number(target.dataset.duiScrollIndex)];
          if (!offset) continue;
          const restored = restoreElementScroll(target, offset);
          if (!restored && target.dataset.duiScrollStatus === "restored") {
            // A font or image can invalidate an initially matching scroll range.
            target.scrollTo({ left: 0, top: 0, behavior: "instant" });
          }
          target.dataset.duiScrollStatus = restored ? "restored" : "unresolved";
        }
      }
      onNavigationAnchors?.(
        measureModelAnchorCandidates(element.shadowRoot, element, navigationNodeIds),
      );
    };
    measure();
    const frame = requestAnimationFrame(measure);
    const settle = window.setTimeout(measure, 250);
    void document.fonts?.ready.then(() => {
      if (!cancelled) measure();
    });
    const loadingImages = [...(element.shadowRoot?.querySelectorAll("img") ?? [])].filter(
      (image) => !image.complete,
    );
    for (const image of loadingImages) {
      image.addEventListener("load", measure, { once: true });
      image.addEventListener("error", measure, { once: true });
    }
    return () => {
      cancelled = true;
      cancelAnimationFrame(frame);
      window.clearTimeout(settle);
      for (const image of loadingImages) {
        image.removeEventListener("load", measure);
        image.removeEventListener("error", measure);
      }
    };
  }, [
    render.markup,
    render.scrollPositions,
    render.viewport.width,
    render.viewport.height,
    navigationNodeIds,
    onNavigationAnchors,
  ]);
  const unresolvedTitle = render.unresolved.join("\n");
  const logicalWidth = render.viewport.width;
  const logicalHeight = render.viewport.height;
  const scale = logicalWidth > 0 && fitWidth > 0 ? Math.min(1, fitWidth / logicalWidth) : 1;
  return (
    <div
      ref={frame}
      className="approximate-model-frame"
      data-viewport={logicalHeight === undefined ? undefined : "true"}
      style={
        logicalHeight === undefined
          ? undefined
          : { aspectRatio: `${logicalWidth} / ${logicalHeight}` }
      }
    >
      <div
        ref={host}
        className="approximate-model-content"
        aria-hidden="true"
        data-logical-width={logicalWidth}
        data-logical-height={logicalHeight}
        style={{
          width: `${logicalWidth}px`,
          height: logicalHeight === undefined ? undefined : `${logicalHeight}px`,
          transform: scale === 1 ? undefined : `scale(${scale})`,
        }}
      />
      {showUnresolved && render.unresolved.length > 0 && unresolvedLabel && (
        <span className="approximate-model-unresolved" title={unresolvedTitle}>
          {unresolvedLabel}
        </span>
      )}
    </div>
  );
}
