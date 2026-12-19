import { useContext, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { SourceCardBody } from "../../components/NativeSourceEvidence";
import { Button } from "../../components/ui/button";
import { MapCardGuides } from "./MapCardGuides";
import {
  isNotCaptured,
  splitRedirectedFrom,
  type Cell,
  type Screen,
} from "../../data/overview";
import { useI18n } from "../../i18n/LocaleContext";
import {
  ApproximateModelFrame,
  HideUnresolvedMarkersContext,
  useApproximateModelRender,
} from "../model/ApproximateModelFrame";
import type { Model, SourceModelRenderer } from "../model/modelDocument";
import type { SourceInputRenderContext, SourceInputs } from "../model/sourceInputs";
import { executionLabel } from "../model/executionStatus";
import { executionRouteForScreen, useExecutedExpansion } from "../model/useExecutedExpansion";
import { SourceStatePicker } from "../model/StatePicker";
import { defaultModelViewportHeight } from "../../model/selection";
import {
  resolveCardDiffImageUrl,
  type CanvasDiffVisualMode,
  type ScreenCanvasDiff,
} from "../../model/canvasDiff";
import type { ModelAnchorCandidate } from "../../model/linkAnchors";

export function isOverlayPath(path: string): boolean {
  return path.includes("#overlay:");
}

export function routeName(path: string) {
  const overlayIdx = path.indexOf("#overlay:");
  if (overlayIdx >= 0) {
    const slug = path.slice(overlayIdx + "#overlay:".length);
    return slug.replace(/-/g, " ") || "Overlay";
  }
  return path.split("?")[0].split("/").filter(Boolean).slice(-2).join("/") || path;
}

export function captureBadgeCounts(cells: Cell[]) {
  return {
    notCaptured: cells.filter(isNotCaptured).length,
    unverifiedAfterCapture: cells.filter((c) => c.status === "unverified" && !isNotCaptured(c))
      .length,
    unavailable: cells.filter((c) => c.status === "unrenderable").length,
  };
}

/** Redirect badge labelled from each edge's own model evidence: a declared redirect is a
    router declaration, `observed-all-states` was proven by execution in every state. */
export function RedirectedFromBadge({ entries }: { entries: Screen["redirectedFrom"] }) {
  const { t } = useI18n();
  if (!entries || entries.length === 0) return null;
  const { declared, observed } = splitRedirectedFrom(entries);
  const routes = entries.map((entry) => entry.route).join(" ");
  return (
    <>
      {declared.length > 0 && (
        <small className="card-redirected-from" data-redirected-from={routes}>
          <span aria-hidden="true">↪ </span>
          {t.redirectedFrom(declared.join(", "))}
        </small>
      )}
      {observed.length > 0 && (
        <small className="card-redirected-from" data-redirected-from={routes}>
          <span aria-hidden="true">↪ </span>
          {t.observedRedirectFrom(observed.join(", "))}
        </small>
      )}
    </>
  );
}

export function CaptureCard({
  screen,
  cell,
  imageUrl,
  selected = false,
  related = false,
  dimmed = false,
  cardWidth,
  frameHeight,
  modelWidth,
  openComments = 0,
  screenDiff,
  diffVisualMode = "after",
  beforeRunKey,
  afterRunKey,
  snapshotUrl,
  small = false,
  overlay,
  live,
  sourceModel,
  modelRenderer,
  modelHeight,
  modelInput,
  sourceInputs,
  requestedState,
  onSelectSourceState,
  modelNavigationNodeIds,
  onModelAnchors,
}: {
  screen: Screen;
  cell?: Cell;
  imageUrl: (name: string) => string;
  /** The capture's HTML snapshot, drawn over the PNG once it has loaded. */
  snapshotUrl?: string;
  /** Drawn small on screen: the capture's thumbnail stands in for the PNG when it has one. */
  small?: boolean;
  /** Drawn over the capture in its own coordinates, such as where link edges start. */
  overlay?: ReactNode;
  /** A card without a capture, rendered from source in the running app. */
  live?: {
    frame?: { src: string; width: number; height: number };
    error?: string;
    pending: boolean;
    /** Ask for the frame; rendering holds a browser, so it never starts on its own. */
    request?: () => void;
  };
  selected?: boolean;
  related?: boolean;
  dimmed?: boolean;
  cardWidth?: number;
  frameHeight?: number;
  /** Logical capture/viewport width for source-model rendering, before card chrome. */
  modelWidth?: number;
  openComments?: number;
  screenDiff?: ScreenCanvasDiff;
  diffVisualMode?: CanvasDiffVisualMode;
  beforeRunKey?: string;
  afterRunKey?: string;
  /** Frozen source model and its replaceable renderer for source-model archives. */
  sourceModel?: Model;
  modelRenderer?: SourceModelRenderer;
  /** Explicit logical viewport height for the source model, when one is selected. */
  modelHeight?: number;
  /** Explicit archived fixture values for the selected source-input state. */
  modelInput?: SourceInputRenderContext;
  /** Immutable source-input states and the URL state they are browsed through. */
  sourceInputs?: SourceInputs;
  requestedState?: string | null;
  onSelectSourceState?: (state: string) => void;
  modelNavigationNodeIds?: ReadonlySet<string>;
  onModelAnchors?: (candidates: ModelAnchorCandidate[]) => void;
}) {
  const { t } = useI18n();
  const hideUnresolvedMarkers = useContext(HideUnresolvedMarkersContext);
  const logicalModelWidth =
    modelWidth && modelWidth > 0 ? modelWidth : cardWidth && cardWidth > 0 ? cardWidth : 390;
  const logicalModelHeight =
    modelHeight ?? defaultModelViewportHeight(modelWidth ?? 0, frameHeight ?? 0);
  const execution = useExecutedExpansion({
    runKey: afterRunKey,
    selected,
    component: screen.component,
    route: executionRouteForScreen(sourceModel, screen),
    width: logicalModelWidth,
    height: logicalModelHeight,
    state: requestedState,
    sourceModel: screenDiff ? undefined : sourceModel,
  });
  const renderedSourceModel = execution.model ?? sourceModel;
  const modelRender = useApproximateModelRender(
    modelRenderer,
    renderedSourceModel,
    screen.component,
    logicalModelWidth,
    logicalModelHeight,
    imageUrl,
    modelInput,
  );
  const showStatePicker = Boolean(
    sourceModel && screen.component && sourceInputs && onSelectSourceState,
  );
  const [loadedSize, setLoadedSize] = useState<{
    src: string;
    w: number;
    h: number;
  } | null>(null);
  const { notCaptured, unverifiedAfterCapture, unavailable } = captureBadgeCounts(screen.cells);
  const logicalCardWidth = modelWidth ?? cardWidth;
  const large = Boolean(logicalCardWidth && logicalCardWidth >= 800);
  const thumbnail = small && !screenDiff ? cell?.thumbnail : undefined;
  const fallbackSrc = thumbnail
    ? imageUrl(thumbnail)
    : cell?.image
      ? imageUrl(cell.image)
      : undefined;
  const resolvedSrc = resolveCardDiffImageUrl(
    diffVisualMode,
    screenDiff,
    beforeRunKey,
    afterRunKey,
    fallbackSrc,
  );
  // The image takes precedence in the frame. Its caption and geometry must
  // describe that capture even when an approximate model is also available.
  const modelCard = !screenDiff && !resolvedSrc ? modelRender : undefined;
  const sourceCard = !resolvedSrc && screen.cells.length === 0 ? screen.nativeSource : undefined;
  const displayedImage =
    resolvedSrc === fallbackSrc
      ? cell?.image
      : screenDiff?.afterImage && resolvedSrc === imageUrl(screenDiff.afterImage)
        ? screenDiff.afterImage
        : undefined;
  const activeLoaded = resolvedSrc && loadedSize?.src === resolvedSrc ? loadedSize : null;
  // A thumbnail's own pixels are not the capture's: the capture keeps its recorded size.
  const naturalW = thumbnail ? cell?.imageWidth : (activeLoaded?.w ?? cell?.imageWidth);
  const naturalH = thumbnail ? cell?.imageHeight : (activeLoaded?.h ?? cell?.imageHeight);
  const diffClass = screenDiff ? ` diff-${screenDiff.kind}` : "";
  const renderChangeCount = screenDiff?.renderDiff?.changes.length ?? 0;
  const diffBadgeText = screenDiff
    ? screenDiff.kind === "added"
      ? t.diffAdded
      : screenDiff.kind === "removed"
        ? t.diffRemoved
        : renderChangeCount > 0
          ? `${t.diffChanged} · ${t.canvasDiffElementsCount(renderChangeCount)}`
          : screenDiff.maxDiffRatio !== null && screenDiff.maxDiffRatio > 0
            ? `${t.diffChanged} · ${(screenDiff.maxDiffRatio * 100).toFixed(1)}%`
            : t.diffChanged
    : null;
  const showRenderBoxes =
    diffVisualMode === "render" && Boolean(screenDiff && renderChangeCount > 0);
  const capW = Math.max(1, screenDiff?.captureWidth ?? naturalW ?? cell?.width ?? 1280);
  const capH = Math.max(1, screenDiff?.captureHeight ?? naturalH ?? frameHeight ?? 800);
  // The snapshot is laid out at the capture width and scaled to the frame, like the PNG.
  const frameRef = useRef<HTMLDivElement>(null);
  const [frameWidth, setFrameWidth] = useState(0);
  const [loadedSnapshot, setLoadedSnapshot] = useState<string | null>(null);
  useLayoutEffect(() => {
    const frame = frameRef.current;
    if (!snapshotUrl || !frame) return;
    const observer = new ResizeObserver(([entry]) => setFrameWidth(entry!.contentRect.width));
    observer.observe(frame);
    return () => observer.disconnect();
  }, [snapshotUrl]);
  const snapshotW = cell?.imageWidth ?? naturalW;
  const snapshotH = cell?.imageHeight ?? naturalH;
  return (
    <article
      className={
        "screen-card" +
        (selected ? " selected" : "") +
        (related ? " related" : "") +
        (dimmed ? " dimmed" : "") +
        (large ? " screen-card-large" : "") +
        diffClass
      }
      style={cardWidth ? { width: `${cardWidth}px` } : undefined}
      data-selected={selected ? "true" : undefined}
      data-related={related ? "true" : undefined}
      data-dimmed={dimmed ? "true" : undefined}
      data-diff-kind={screenDiff?.kind}
      data-card-width={cardWidth}
      data-open-comments={openComments > 0 ? openComments : undefined}
      title={screen.path}
    >
      <div
        ref={frameRef}
        className={sourceCard ? "source-frame" : modelCard ? "model-frame-shell" : "capture-frame"}
        data-showing={
          snapshotUrl && loadedSnapshot === snapshotUrl
            ? "snapshot"
            : modelCard
              ? "model"
              : !resolvedSrc && live?.frame
                ? "live"
                : "png"
        }
        style={
          sourceCard || modelCard
            ? undefined
            : !resolvedSrc && live?.frame
              ? { aspectRatio: `${live.frame.width} / ${live.frame.height}` }
              : naturalW && naturalH
                ? { aspectRatio: `${naturalW} / ${naturalH}` }
                : cardWidth && frameHeight
                  ? { aspectRatio: `${cardWidth} / ${frameHeight}` }
                  : undefined
        }
      >
        {resolvedSrc ? (
          <img
            alt=""
            src={resolvedSrc}
            loading="lazy"
            decoding="async"
            onError={() => setLoadedSize(null)}
            onLoad={(event) => {
              const img = event.currentTarget;
              if (img.naturalWidth > 0 && img.naturalHeight > 0) {
                setLoadedSize({
                  src: resolvedSrc,
                  w: img.naturalWidth,
                  h: img.naturalHeight,
                });
              }
            }}
          />
        ) : modelCard ? (
          <ApproximateModelFrame
            selected={selected}
            render={modelCard}
            unresolvedLabel={
              modelCard.unresolved.length > 0
                ? t.unresolvedModelParts(modelCard.unresolved.length)
                : undefined
            }
            showUnresolved={false}
            navigationNodeIds={modelNavigationNodeIds}
            onNavigationAnchors={onModelAnchors}
          />
        ) : sourceCard ? (
          <SourceCardBody source={sourceCard} preview={screen.sourcePreview} />
        ) : live?.frame ? (
          <img className="live-frame" alt="" src={live.frame.src} />
        ) : live?.pending ? (
          <div className="missing-frame-copy" aria-busy="true">
            <span>{t.liveRendering}</span>
          </div>
        ) : live?.error ? (
          <div className="missing-frame-copy">
            <span>{t.liveRenderFailed}</span>
            <small>{live.error}</small>
          </div>
        ) : live?.request ? (
          <div className="missing-frame-copy">
            <Button
              size="sm"
              variant="outline"
              className="nodrag nopan"
              data-live-render=""
              onClick={(event) => {
                event.stopPropagation();
                live.request?.();
              }}
            >
              {t.liveRender}
            </Button>
          </div>
        ) : (
          <div className="missing-frame-copy">
            <span>{cell ? "Missing image" : "No capture at this width"}</span>
            {cell?.reason && <small>{cell.reason}</small>}
          </div>
        )}
        {snapshotUrl && snapshotW && snapshotH && frameWidth > 0 && (
          <iframe
            className={
              "card-snapshot" + (loadedSnapshot === snapshotUrl ? " card-snapshot-loaded" : "")
            }
            src={snapshotUrl}
            sandbox=""
            title={screen.path}
            tabIndex={-1}
            aria-hidden="true"
            onLoad={() => setLoadedSnapshot(snapshotUrl)}
            style={{
              width: `${snapshotW}px`,
              height: `${snapshotH}px`,
              transform: `scale(${frameWidth / snapshotW})`,
            }}
          />
        )}
        {cell && displayedImage && activeLoaded && (
          <MapCardGuides
            screen={screen}
            entry={cell}
            image={displayedImage}
            aspectRatio={activeLoaded.w / activeLoaded.h}
          />
        )}
        {isOverlayPath(screen.path) && <span className="card-overlay-pill">MODAL</span>}
        {showRenderBoxes && screenDiff?.renderDiff && (
          <div className="render-diff-box-layer" aria-hidden="true">
            {screenDiff.renderDiff.changes.slice(0, 24).map((chg) => {
              const rect = chg.afterRect ?? chg.beforeRect;
              if (!rect || rect.width <= 0 || rect.height <= 0) return null;
              const leftPct = Math.max(0, Math.min(100, (rect.x / capW) * 100));
              const topPct = Math.max(0, Math.min(100, (rect.y / capH) * 100));
              const wPct = Math.max(1, Math.min(100 - leftPct, (rect.width / capW) * 100));
              const hPct = Math.max(1, Math.min(100 - topPct, (rect.height / capH) * 100));
              const cls =
                chg.kind === "added"
                  ? "render-diff-box-added"
                  : chg.kind === "removed"
                    ? "render-diff-box-removed"
                    : "render-diff-box-changed";
              return (
                <span
                  key={`${chg.kind}:${chg.id}`}
                  className={`render-diff-box ${cls}`}
                  title={chg.summary}
                  style={{
                    left: `${leftPct}%`,
                    top: `${topPct}%`,
                    width: `${wPct}%`,
                    height: `${hPct}%`,
                  }}
                />
              );
            })}
          </div>
        )}
        {diffBadgeText && screenDiff && (
          <span className={`card-diff-pill card-diff-pill-${screenDiff.kind}`}>
            {diffBadgeText}
          </span>
        )}
        {(resolvedSrc || modelCard) && overlay}
      </div>
      <div className="card-caption">
        <strong>{screen.nativeSource?.name ?? screen.name ?? routeName(screen.path)}</strong>
        <RedirectedFromBadge entries={screen.redirectedFrom} />
        {screen.sourceLocation && (
          <small className="card-source-location">
            {screen.sourceLocation.file}
            {screen.sourceLocation.line === undefined ? "" : ":" + screen.sourceLocation.line}
          </small>
        )}
        {showStatePicker && (
          <span className="card-state-control nodrag nopan">
            <SourceStatePicker
              model={sourceModel}
              inputs={sourceInputs}
              component={screen.component}
              requestedState={requestedState ?? null}
              screenName={screen.nativeSource?.name ?? screen.name ?? routeName(screen.path)}
              onSelect={onSelectSourceState!}
            />
          </span>
        )}
        {modelCard && (
          <output
            data-execution-status={execution.status}
            data-execution-origin={execution.origin}
            data-execution-mocked={execution.mocked}
            data-execution-reason={execution.reason}
            data-execution-language={execution.language}
            data-execution-language-source={execution.languageSource}
          >
            {executionLabel(t, execution)}
          </output>
        )}
        {modelCard && modelCard.unresolved.length > 0 && (
          <small
            title={modelCard.unresolved.join("\n")}
            style={{ visibility: hideUnresolvedMarkers ? "hidden" : undefined }}
          >
            {t.unresolvedModelParts(modelCard.unresolved.length)}
          </small>
        )}
        {openComments > 0 && (
          <small className="card-comment-badge" title={openComments + " unresolved comments"}>
            {t.comments} {openComments}
          </small>
        )}
        {notCaptured > 0 && (
          <small title={notCaptured + " planned cells never captured"}>
            {t.notCaptured} {notCaptured}
          </small>
        )}
        {unverifiedAfterCapture > 0 && (
          <small title={unverifiedAfterCapture + " captured cells without passing verification"}>
            {t.unverifiedAfterCapture} {unverifiedAfterCapture}
          </small>
        )}
        {unavailable > 0 && (
          <small>
            {t.unrenderable} {unavailable}
          </small>
        )}
      </div>
    </article>
  );
}
