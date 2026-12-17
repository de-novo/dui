import {
  Fragment,
  memo,
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent as ReactKeyboardEvent,
  type MouseEvent as ReactMouseEvent,
  type PointerEvent as ReactPointerEvent,
  type ReactNode,
} from "react";

import { Maximize, Map as MapIcon, Minus, Plus, Search } from "lucide-react";
import { useI18n } from "../../i18n/LocaleContext";
import { prioritizeMapInput } from "../model/cardMount";
import { MapGuideOptions } from "./MapCardGuides";
import { CaptureCard } from "./CaptureCard";
import { clearLane, layoutMap } from "./layout";
import { cardCell, type EdgeStart } from "../../model/selection";
import {
  anchorsTo,
  modelAnchorsTo,
  modelEdgeNodeIdsByPair,
  navigationSources,
  screenPairKey,
  treeCell,
  type AnchorBox,
  type ModelAnchorCandidate,
} from "../../model/linkAnchors";
import {
  SNAPSHOT_MIN_SCREEN_WIDTH,
  THUMBNAIL_WIDTH,
  snapshotUsable,
  useSnapshotFrame,
} from "./snapshotSlots";
import { liveCell, useLiveFrame } from "./liveFrames";
import {
  createCanvas,
  panCanvas2DView,
  zoomCanvas2DViewAt,
  type Canvas2DSceneInput,
  type Canvas2DViewState,
  type DenovoCanvas2DRuntime,
} from "@de-novo/canvas/2d";
import "@de-novo/canvas/styles.css";
import type { Cell, Screen, ScreenMap as Archive } from "../../data/overview";
import type { Model, SourceModelRenderer } from "../model/modelDocument";
import type { SourceInputRenderContext, SourceInputs } from "../model/sourceInputs";
import type { CanvasDiffVisualMode, ScreenCanvasDiff } from "../../model/canvasDiff";

/** Where an outgoing link edge starts on a card: the first anchor to its target, and the others. */
type CardAnchor = {
  id: string;
  /** The card border the edge leaves through: the nearer of top and bottom. */
  exit: "up" | "down";
  box: AnchorBox;
  others: AnchorBox[];
};

function sameModelAnchorCandidates(
  a: readonly ModelAnchorCandidate[] | undefined,
  b: readonly ModelAnchorCandidate[],
): boolean {
  if ((a?.length ?? 0) !== b.length) return false;
  return (a ?? []).every(
    (candidate, index) =>
      candidate.nodeId === b[index].nodeId &&
      candidate.href === b[index].href &&
      candidate.box.x === b[index].box.x &&
      candidate.box.y === b[index].box.y &&
      candidate.box.width === b[index].box.width &&
      candidate.box.height === b[index].box.height,
  );
}

type Point = { x: number; y: number };
type SceneNode = NonNullable<Canvas2DSceneInput["nodes"]>[number];
type Camera = { width: number; height: number; view: Canvas2DViewState };

// A fixed 2% floor clips large maps even after Fit. Keep room for
// overview navigation down to about one pixel per phone-width card.
const minMapZoom = 0.0025;

function cssColor(name: string, fallback: string): string {
  if (typeof getComputedStyle !== "function") return fallback;
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim() || fallback;
}
const maxMapZoom = 3;
const mapLayer = "screens";
const emptyScene: Canvas2DSceneInput = {
  id: "dui-screen-map-empty",
  mode: "2d",
  background: "transparent",
  layers: [{ id: mapLayer, name: "Screens" }],
  nodes: [],
};

const clampZoom = (zoom: number) => Math.min(maxMapZoom, Math.max(minMapZoom, zoom));

type Port = "top" | "right" | "bottom" | "left";
type EdgeVisual = {
  id: string;
  source: string;
  target: string;
  path: string;
  label?: string;
  labelPoint: Point;
  above: boolean;
  focused: boolean;
  stroke: string;
  strokeWidth: number;
  dash?: string;
  opacity: number;
  ariaLabel: string;
};

function portPoint(
  port: Port,
  x: number,
  y: number,
  width: number,
  height: number,
  kind: "source" | "target",
): Point {
  // React Flow's map handles sat at 46% on the source side and 54% on the
  // target side, which keeps opposing edges in a bidirectional pair apart.
  const along = kind === "source" ? 0.46 : 0.54;
  switch (port) {
    case "left":
      return { x, y: y + height * along };
    case "right":
      return { x: x + width, y: y + height * along };
    case "top":
      return { x: x + width * along, y };
    case "bottom":
      return { x: x + width * along, y: y + height };
  }
}

function buildRoundedPolyline(pts: Point[], radius = 24): string {
  if (pts.length < 2) return "";
  let d = `M ${pts[0].x} ${pts[0].y}`;
  for (let i = 1; i < pts.length - 1; i += 1) {
    const prev = pts[i - 1];
    const curr = pts[i];
    const next = pts[i + 1];
    const dx1 = curr.x - prev.x;
    const dy1 = curr.y - prev.y;
    const dx2 = next.x - curr.x;
    const dy2 = next.y - curr.y;
    const len1 = Math.hypot(dx1, dy1);
    const len2 = Math.hypot(dx2, dy2);
    if (len1 < 1 || len2 < 1) {
      d += ` L ${curr.x} ${curr.y}`;
      continue;
    }
    const r = Math.min(radius, len1 / 2, len2 / 2);
    const p1x = curr.x - (dx1 / len1) * r;
    const p1y = curr.y - (dy1 / len1) * r;
    const p2x = curr.x + (dx2 / len2) * r;
    const p2y = curr.y + (dy2 / len2) * r;
    d += ` L ${p1x} ${p1y} Q ${curr.x} ${curr.y} ${p2x} ${p2y}`;
  }
  const last = pts[pts.length - 1];
  d += ` L ${last.x} ${last.y}`;
  return d;
}

function withoutDuplicatePoints(points: Point[]): Point[] {
  return points.filter(
    (point, index) =>
      index === 0 ||
      Math.abs(point.x - points[index - 1].x) > 0.001 ||
      Math.abs(point.y - points[index - 1].y) > 0.001,
  );
}

function smoothStepPath(
  source: Point,
  target: Point,
  sourcePort: Port,
  targetPort: Port,
  offset: number,
): { path: string; label: Point } {
  const direction = (port: Port): Point =>
    port === "left"
      ? { x: -1, y: 0 }
      : port === "right"
        ? { x: 1, y: 0 }
        : port === "top"
          ? { x: 0, y: -1 }
          : { x: 0, y: 1 };
  const sourceDirection = direction(sourcePort);
  const targetDirection = direction(targetPort);
  const sourceStub = {
    x: source.x + sourceDirection.x * offset,
    y: source.y + sourceDirection.y * offset,
  };
  const targetStub = {
    x: target.x + targetDirection.x * offset,
    y: target.y + targetDirection.y * offset,
  };
  let points: Point[];
  let label: Point;
  if (sourceDirection.x !== 0) {
    const midX = (sourceStub.x + targetStub.x) / 2;
    points = [
      source,
      sourceStub,
      { x: midX, y: sourceStub.y },
      { x: midX, y: targetStub.y },
      targetStub,
      target,
    ];
    label = { x: midX, y: (source.y + target.y) / 2 };
  } else {
    const midY = (sourceStub.y + targetStub.y) / 2;
    points = [
      source,
      sourceStub,
      { x: sourceStub.x, y: midY },
      { x: targetStub.x, y: midY },
      targetStub,
      target,
    ];
    label = { x: (source.x + target.x) / 2, y: midY };
  }
  return { path: buildRoundedPolyline(withoutDuplicatePoints(points), 24), label };
}

function edgePath({
  source,
  target,
  sourcePort,
  targetPort,
  anchored,
  multiColumn,
  gutterY,
  colGap,
}: {
  source: Point;
  target: Point;
  sourcePort: Port;
  targetPort: Port;
  anchored?: { outY: number; sideX: number };
  multiColumn: boolean;
  gutterY?: number;
  colGap: number;
}): { path: string; label: Point } {
  if (anchored) {
    // Out of the card beside the anchor, never across the capture's content.
    const dir = target.x >= anchored.sideX ? 1 : -1;
    const stub = Math.min(88, Math.max(44, colGap * 0.34));
    const exitX = anchored.sideX + dir * stub;
    const entryX = target.x - dir * stub;
    const route =
      multiColumn && gutterY !== undefined
        ? [
            { x: exitX, y: gutterY },
            { x: entryX, y: gutterY },
            { x: entryX, y: target.y },
          ]
        : [{ x: exitX, y: target.y }];
    return {
      path: buildRoundedPolyline(
        [
          source,
          { x: source.x, y: anchored.outY },
          { x: exitX, y: anchored.outY },
          ...route,
          target,
        ],
        28,
      ),
      label:
        multiColumn && gutterY !== undefined
          ? { x: (exitX + entryX) / 2, y: gutterY }
          : { x: exitX, y: (anchored.outY + target.y) / 2 },
    };
  }
  if (multiColumn && gutterY !== undefined) {
    const dir = target.x >= source.x ? 1 : -1;
    const stub = Math.min(88, Math.max(44, colGap * 0.34));
    const exitX = source.x + dir * stub;
    const entryX = target.x - dir * stub;
    return {
      path: buildRoundedPolyline(
        [
          source,
          { x: exitX, y: source.y },
          { x: exitX, y: gutterY },
          { x: entryX, y: gutterY },
          { x: entryX, y: target.y },
          target,
        ],
        28,
      ),
      label: { x: (exitX + entryX) / 2, y: gutterY },
    };
  }
  return smoothStepPath(
    source,
    target,
    sourcePort,
    targetPort,
    Math.min(80, Math.max(36, colGap * 0.28)),
  );
}

function cardHtmlNode(screen: Screen, position: Point, width: number, height: number): SceneNode {
  return {
    id: screen.id,
    layerId: mapLayer,
    type: "html",
    html: screen.id,
    position: [position.x, position.y],
    rotation: 0,
    scale: [1, 1],
    width,
    height,
    visible: true,
    locked: true,
    metadata: {},
    parentId: null,
  } as SceneNode;
}

const percent = (fraction: number) => `${fraction * 100}%`;
const anchorBoxStyle = (box: AnchorBox) => ({
  left: percent(box.x),
  top: percent(box.y),
  width: percent(box.width),
  height: percent(box.height),
});

/** The points link edges leave a card from, placed in the capture's coordinates so they sit on
 * the anchor in the PNG and in the HTML snapshot alike. A selected card outlines every anchor
 * of its outgoing links. */
function LinkAnchors({ anchors, selected }: { anchors: CardAnchor[]; selected: boolean }) {
  return (
    <div className="link-anchor-layer" aria-hidden="true">
      {anchors.map(({ id, exit, box, others }) => {
        const x = box.x + box.width / 2;
        const y = exit === "up" ? box.y : box.y + box.height;
        return (
          <Fragment key={id}>
            {selected && (
              <>
                <span className="link-anchor-box" style={anchorBoxStyle(box)} />
                {others.map((other, i) => (
                  <span
                    key={i}
                    className="link-anchor-box link-anchor-box-other"
                    style={anchorBoxStyle(other)}
                  />
                ))}
              </>
            )}
            <span className="link-anchor-dot" style={{ left: percent(x), top: percent(y) }} />
          </Fragment>
        );
      })}
    </div>
  );
}

function wantsSnapshotFrame(
  cell: Cell | undefined,
  screenDiff: ScreenCanvasDiff | undefined,
  camera: Camera | null,
  cardWidth: number,
  position: Point,
  height: number,
): boolean {
  if (snapshotUsable(cell?.snapshot).show !== "snapshot" || screenDiff || !camera) return false;
  const { view } = camera;
  const zoom = view.zoom;
  return Boolean(
    cardWidth * zoom >= SNAPSHOT_MIN_SCREEN_WIDTH &&
    position.x * zoom + view.offset[0] < camera.width &&
    (position.x + cardWidth) * zoom + view.offset[0] > 0 &&
    position.y * zoom + view.offset[1] < camera.height &&
    (position.y + height) * zoom + view.offset[1] > 0,
  );
}

// Fit and measurement change the outer card position and compositor hints.
// Keep the content mounted with its own selection, theme and execution updates.
const CardContent = memo(CaptureCard);

const MeasuredCard = memo(function MeasuredCard({
  position,
  height,
  tile,
  onCardClick,
  onCardKeyDown,
  onCardPointerEnter,
  onCardPointerLeave,
  id,
  cardWidth,
  cell,
  snapshotWanted,
  small,
  selected,
  related,
  anchors,
  screen,
  width,
  liveRun,
  sourceModel,
  modelRenderer,
  modelHeight,
  modelInput,
  sourceInputs,
  requestedState,
  onSelectSourceState,
  dimmed,
  openComments,
  imageUrl,
  screenDiff,
  diffVisualMode,
  beforeRunKey,
  afterRunKey,
  frameHeight,
  observeHeight,
  modelNavigationNodeIds,
  onModelAnchors,
}: {
  position: Point;
  height: number;
  tile: boolean;
  onCardClick: (event: ReactMouseEvent<HTMLDivElement>) => void;
  onCardKeyDown: (event: ReactKeyboardEvent<HTMLDivElement>) => void;
  onCardPointerEnter: (event: ReactPointerEvent<HTMLDivElement>) => void;
  onCardPointerLeave: (event: ReactPointerEvent<HTMLDivElement>) => void;
  id: string;
  cardWidth: number;
  cell?: Cell;
  snapshotWanted: boolean;
  small: boolean;
  selected: boolean;
  related: boolean;
  anchors?: CardAnchor[];
  screen: Screen;
  width: number;
  liveRun?: string;
  sourceModel?: Model;
  modelRenderer?: SourceModelRenderer;
  modelHeight?: number;
  modelInput?: SourceInputRenderContext;
  sourceInputs?: SourceInputs;
  requestedState?: string | null;
  onSelectSourceState?: (state: string) => void;
  dimmed: boolean;
  openComments: number;
  imageUrl: (name: string) => string;
  screenDiff?: ScreenCanvasDiff;
  diffVisualMode?: CanvasDiffVisualMode;
  beforeRunKey?: string;
  afterRunKey?: string;
  frameHeight: number;
  observeHeight: (element: HTMLElement) => () => void;
  modelNavigationNodeIds?: ReadonlySet<string>;
  onModelAnchors?: (id: string, candidates: ModelAnchorCandidate[]) => void;
}) {
  const root = useRef<HTMLDivElement>(null);
  const granted = useSnapshotFrame(id, snapshotWanted);
  const live = liveRun && !screenDiff ? liveCell(screen, cell, width) : undefined;
  const [requested, setRequested] = useState(false);
  const liveFrame = useLiveFrame(liveRun, live, requested);
  const reportModelAnchors = useCallback(
    (candidates: ModelAnchorCandidate[]) => onModelAnchors?.(id, candidates),
    [id, onModelAnchors],
  );

  useLayoutEffect(() => {
    const element = root.current;
    if (!element) return;
    return observeHeight(element);
  }, [observeHeight]);

  return (
    <div
      className={[
        "react-flow__node denovo-html-node",
        selected && "selected-screen",
        dimmed && "diff-muted",
        related && "related-screen",
      ]
        .filter(Boolean)
        .join(" ")}
      data-id={id}
      data-overview-tile={tile || undefined}
      // Card bodies can contain their own controls, so a native button would nest them.
      // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role
      role="button"
      tabIndex={0}
      aria-label={id}
      onClick={onCardClick}
      onKeyDown={onCardKeyDown}
      onPointerEnter={onCardPointerEnter}
      onPointerLeave={onCardPointerLeave}
      style={{
        width: cardWidth,
        height,
        willChange: tile ? "transform" : undefined,
        transform: `translate(${position.x}px, ${position.y}px)`,
      }}
    >
      <div ref={root} className="denovo-html-scaler" style={{ width: cardWidth }}>
        <CardContent
          screen={screen}
          cell={cell}
          imageUrl={imageUrl}
          snapshotUrl={granted && cell?.snapshot ? imageUrl(cell.snapshot.file) : undefined}
          small={small}
          overlay={anchors && <LinkAnchors anchors={anchors} selected={selected} />}
          live={live ? { ...liveFrame, request: () => setRequested(true) } : undefined}
          sourceModel={sourceModel}
          modelRenderer={modelRenderer}
          selected={selected}
          related={related}
          dimmed={dimmed}
          cardWidth={cardWidth}
          frameHeight={frameHeight}
          modelWidth={width}
          modelHeight={modelHeight}
          modelInput={modelInput}
          sourceInputs={sourceInputs}
          requestedState={requestedState}
          onSelectSourceState={onSelectSourceState}
          modelNavigationNodeIds={modelNavigationNodeIds}
          onModelAnchors={onModelAnchors ? reportModelAnchors : undefined}
          openComments={openComments}
          screenDiff={screenDiff}
          diffVisualMode={diffVisualMode}
          beforeRunKey={beforeRunKey}
          afterRunKey={afterRunKey}
        />
      </div>
    </div>
  );
});

function viewportOf(runtime: DenovoCanvas2DRuntime): { width: number; height: number } {
  const rect = runtime.canvas.getBoundingClientRect();
  return { width: Math.max(1, rect.width), height: Math.max(1, rect.height) };
}

function fitCamera(
  runtime: DenovoCanvas2DRuntime,
  bounds: { minX: number; minY: number; maxX: number; maxY: number },
  padding: { left: number; right: number; top: number; bottom: number },
): Canvas2DViewState {
  const viewport = viewportOf(runtime);
  const contentWidth = Math.max(1, bounds.maxX - bounds.minX);
  const contentHeight = Math.max(1, bounds.maxY - bounds.minY);
  const availableWidth = Math.max(1, viewport.width - padding.left - padding.right);
  const availableHeight = Math.max(1, viewport.height - padding.top - padding.bottom);
  const zoom = clampZoom(Math.min(availableWidth / contentWidth, availableHeight / contentHeight));
  const centreX = padding.left + availableWidth / 2;
  const centreY = padding.top + availableHeight / 2;
  return {
    offset: [
      centreX - ((bounds.minX + bounds.maxX) / 2) * zoom,
      centreY - ((bounds.minY + bounds.maxY) / 2) * zoom,
    ],
    zoom,
  } as Canvas2DViewState;
}

function ControlButton({
  label,
  title,
  pressed,
  className,
  onClick,
  children,
}: {
  label: string;
  title?: string;
  pressed?: boolean;
  className?: string;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      className={`react-flow__controls-button map-canvas-control${className ? ` ${className}` : ""}`}
      onClick={onClick}
      aria-label={label}
      aria-pressed={pressed}
      title={title ?? label}
    >
      {children}
    </button>
  );
}

export function ScreenMap({
  desktop,
  mapOptions,
  openSearch,
  railInset,
  topInset = 0,
  archive,
  width,
  mode,
  edgeStart = "element",
  liveRun,
  sourceModel,
  modelRenderer,
  modelHeight,
  modelInput,
  sourceInputs,
  requestedState,
  onSelectSourceState,
  selectedId,
  focusActive = false,
  openCommentsByPath,
  diffsByPath,
  diffActive = false,
  diffVisualMode = "after",
  beforeRunKey,
  afterRunKey,
  imageUrl,
  select,
  onClearSelection,
}: {
  desktop: boolean;
  mapOptions: ReactNode;
  openSearch: () => void;
  railInset: number;
  topInset?: number;
  archive: Archive;
  width: number;
  mode: string;
  /** Where link edges start: the anchor element on the capture, or the card border. */
  edgeStart?: EdgeStart;
  /** Render cards without a capture from source (the run's project can run). */
  liveRun?: string;
  sourceModel?: Model;
  modelRenderer?: SourceModelRenderer;
  /** Explicit logical viewport height for source-model cards. */
  modelHeight?: number;
  /** Explicit archived fixture values for the selected source-input state. */
  modelInput?: SourceInputRenderContext;
  /** Immutable input states and the URL state, for source-model cards. */
  sourceInputs?: SourceInputs;
  requestedState?: string | null;
  onSelectSourceState?: (state: string) => void;
  selectedId?: string | null;
  focusActive?: boolean;
  openCommentsByPath?: Record<string, number>;
  diffsByPath?: Record<string, ScreenCanvasDiff>;
  diffActive?: boolean;
  diffVisualMode?: CanvasDiffVisualMode;
  beforeRunKey?: string;
  afterRunKey?: string;
  imageUrl: (name: string) => string;
  select: (id: string, active?: Element | null) => void;
  onClearSelection?: () => void;
}) {
  const { t } = useI18n();
  const rootRef = useRef<HTMLDivElement>(null);
  const stageRef = useRef<HTMLDivElement>(null);
  const edgeBackContentRef = useRef<SVGSVGElement>(null);
  const edgeFrontContentRef = useRef<SVGSVGElement>(null);
  const edgeLabelContentRef = useRef<HTMLDivElement>(null);
  const cardContentRef = useRef<HTMLDivElement>(null);
  const runtimeRef = useRef<DenovoCanvas2DRuntime | null>(null);
  const [runtimeVersion, setRuntimeVersion] = useState(0);
  const [miniMap, setMiniMap] = useState(false);
  const [heights, setHeights] = useState<ReadonlyMap<string, number>>(() => new Map());
  const [modelAnchorsByScreen, setModelAnchorsByScreen] = useState<
    ReadonlyMap<string, readonly ModelAnchorCandidate[]>
  >(() => new Map());
  const [hoveredId, setHoveredId] = useState<string | null>(null);
  const [camera, setCamera] = useState<Camera | null>(null);
  const [themeVersion, setThemeVersion] = useState(0);
  const selectRef = useRef(select);
  const lastFit = useRef<Canvas2DViewState | null>(null);
  const expandModelContent = Boolean(sourceModel && modelRenderer);
  const layout = useMemo(
    () => layoutMap(archive, width, mode, heights, expandModelContent),
    [archive, width, mode, heights, expandModelContent],
  );
  const { cardWidth, contentWidth, frameHeight, column, row } = layout.metrics;
  const colGap = column - cardWidth;
  const rowGap = row - frameHeight;
  const strokeWidth = Math.max(2, Math.round(cardWidth / 320));
  const labelFontSize = Math.max(12, Math.round(cardWidth / 48));
  const activeFocusId = hoveredId ?? (focusActive ? selectedId : null);
  const cameraZoom = camera?.view.zoom ?? 1;
  const dimming = Boolean(focusActive && selectedId);
  const edgeFocusActive = Boolean(activeFocusId);

  const { frames, guides } = useContext(MapGuideOptions);
  const showGuides = frames || guides;
  const applyEdgeCamera = useCallback(
    (view: Canvas2DViewState) => {
      const cssTransform = `translate(${view.offset[0]}px, ${view.offset[1]}px) scale(${view.zoom})`;
      for (const ref of [edgeBackContentRef, edgeFrontContentRef]) {
        if (ref.current) ref.current.style.transform = cssTransform;
      }
      if (edgeLabelContentRef.current) {
        edgeLabelContentRef.current.style.transform = cssTransform;
      }
      if (cardContentRef.current) {
        cardContentRef.current.style.transform = cssTransform;
        // A changing inherited variable invalidates every model descendant.
        // Only guide strokes depend on the inverse zoom.
        if (showGuides)
          cardContentRef.current.style.setProperty(
            "--map-guide-unit",
            `${1 / Math.max(view.zoom, minMapZoom)}px`,
          );
        else cardContentRef.current.style.removeProperty("--map-guide-unit");
      }
    },
    [showGuides],
  );

  useLayoutEffect(() => {
    selectRef.current = (...args) => {
      prioritizeMapInput();
      select(...args);
    };
  });

  useEffect(() => {
    const observer = new MutationObserver(() => setThemeVersion((v) => v + 1));
    observer.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ["data-theme"],
    });
    return () => observer.disconnect();
  }, []);

  const observeHeight = useMemo(() => {
    // One delivery covers the full layout pass. Reading computed styles during
    // each card mount forces repeated layout while other previews are inserted.
    const observer = new ResizeObserver((entries) => {
      const measured: [string, number][] = [];
      for (const entry of entries) {
        const id = entry.target.parentElement?.dataset.id;
        const height = entry.contentRect.height;
        if (id && Number.isFinite(height) && height > 0) {
          measured.push([id, Math.round(height * 10) / 10]);
        }
      }
      setHeights((previous) => {
        let next: Map<string, number> | undefined;
        for (const [id, height] of measured) {
          if (Math.abs((previous.get(id) ?? 0) - height) < 0.5) continue;
          next ??= new Map(previous);
          next.set(id, height);
        }
        return next ?? previous;
      });
    });
    return (element: HTMLElement) => {
      observer.observe(element);
      return () => {
        observer.unobserve(element);
      };
    };
  }, []);

  const onModelAnchors = useCallback((id: string, candidates: ModelAnchorCandidate[]) => {
    setModelAnchorsByScreen((previous) => {
      const current = previous.get(id);
      if (sameModelAnchorCandidates(current, candidates)) return previous;
      const next = new Map(previous);
      if (candidates.length > 0) next.set(id, candidates);
      else next.delete(id);
      return next;
    });
  }, []);

  const onCardClick = useCallback((event: ReactMouseEvent<HTMLDivElement>) => {
    const id = event.currentTarget.dataset.id;
    if (id) selectRef.current(id, event.currentTarget);
  }, []);
  const onCardKeyDown = useCallback((event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (event.currentTarget !== event.target || (event.key !== "Enter" && event.key !== " "))
      return;
    event.preventDefault();
    event.stopPropagation();
    const id = event.currentTarget.dataset.id;
    if (id) selectRef.current(id, event.currentTarget);
  }, []);
  const onCardPointerEnter = useCallback((event: ReactPointerEvent<HTMLDivElement>) => {
    setHoveredId(event.currentTarget.dataset.id ?? null);
  }, []);
  const onCardPointerLeave = useCallback((event: ReactPointerEvent<HTMLDivElement>) => {
    const id = event.currentTarget.dataset.id;
    setHoveredId((current) => (current === id ? null : current));
  }, []);

  useEffect(() => {
    const stage = stageRef.current;
    if (!stage) return;
    const runtime = createCanvas(stage, {
      scene: emptyScene,
      renderer: "canvas2d",
      canvas2d: {
        navigation: {
          enablePan: true,
          enableZoom: true,
          minZoom: minMapZoom,
          maxZoom: maxMapZoom,
        },
        minimap: {
          position: "top-right",
          width: 180,
          height: 120,
          interactive: true,
        },
      },
      theme: {
        background:
          document.documentElement.dataset.theme === "dark"
            ? "#141414"
            : cssColor("--background", "#f8f8f8"),
        gridColor: "transparent",
        selectionColor: "transparent",
        overlayColor: "transparent",
      },
    });
    runtimeRef.current = runtime;
    setRuntimeVersion((v) => v + 1);
    return () => {
      runtime.destroy();
      runtimeRef.current = null;
    };
  }, []);

  const padding = useMemo(
    () => ({
      left: railInset + 18,
      right: 18,
      top: Math.max(48, Math.ceil(topInset) + 18),
      bottom: 18,
    }),
    [railInset, topInset],
  );

  const modelAnchorNodeIds = useMemo(
    () => modelEdgeNodeIdsByPair(sourceModel, archive.links),
    [sourceModel, archive.links],
  );
  const modelNavigationNodeIds = useMemo(
    () => navigationSources(archive.links, modelAnchorNodeIds),
    [archive.links, modelAnchorNodeIds],
  );
  const relatedScreens = useMemo(() => {
    const related = new Set<string>();
    if (dimming) {
      for (const link of layout.links) {
        if (link.source === selectedId) related.add(link.target);
        if (link.target === selectedId) related.add(link.source);
      }
    }
    return related;
  }, [layout.links, selectedId, dimming]);

  const anchors = useMemo(() => {
    const placed = new Map(layout.nodes.map((n) => [n.screen.id, n]));
    const bySource = new Map<string, CardAnchor[]>();
    if (diffActive || edgeStart === "card") return bySource;
    for (const link of layout.links) {
      const from = placed.get(link.source);
      const to = placed.get(link.target);
      if (!from || !to || link.origin === "overlay") continue;
      const shown = cardCell(from.screen, width);
      const captured = shown?.image
        ? anchorsTo(treeCell(from.screen, shown), from.screen.path, to.screen.path)
        : [];
      const modelCandidates =
        captured.length === 0 &&
        !shown?.image &&
        sourceModel &&
        modelRenderer &&
        from.screen.component
          ? modelAnchorsTo(
              modelAnchorsByScreen.get(link.source),
              from.screen.path,
              to.screen.path,
              modelAnchorNodeIds.get(screenPairKey(link.source, link.target)),
            )
          : [];
      const [box, ...others] = captured.length > 0 ? captured : modelCandidates;
      if (!box) continue;
      const list = bySource.get(link.source) ?? [];
      list.push({
        id: `anchor:${link.target}`,
        exit: box.y + box.height / 2 < 0.5 ? "up" : "down",
        box,
        others,
      });
      bySource.set(link.source, list);
    }
    return bySource;
  }, [
    layout,
    width,
    diffActive,
    edgeStart,
    sourceModel,
    modelRenderer,
    modelAnchorsByScreen,
    modelAnchorNodeIds,
  ]);

  const edgeVisuals = useMemo<EdgeVisual[]>(() => {
    const positions = new Map(layout.nodes.map((n) => [n.screen.id, n.position]));
    const cardHeights = new Map(
      layout.nodes.map((n) => [n.screen.id, heights.get(n.screen.id) ?? n.frameHeight]),
    );
    // Anchored edges leave a card at staggered distances: of the edges leaving one border
    // toward one side, the one nearest that side stays closest, so their lines never cross.
    const sideOf = (source: string, target: string) =>
      positions.get(target)!.x >= positions.get(source)!.x ? 1 : -1;
    const outRank = new Map<string, number>();
    for (const [source, list] of anchors) {
      for (const anchor of list) {
        const target = anchor.id.slice("anchor:".length);
        const dir = sideOf(source, target);
        const centre = (x: CardAnchor) => x.box.x + x.box.width / 2;
        const rank = list.filter(
          (other) =>
            other.exit === anchor.exit &&
            sideOf(source, other.id.slice("anchor:".length)) === dir &&
            (centre(other) - centre(anchor)) * dir > 0,
        ).length;
        outRank.set(JSON.stringify([source, target]), rank);
      }
    }
    const liftBase = Math.max(16, cardWidth / 32);
    const liftStep = Math.max(8, cardWidth / 48);
    const cardRects = layout.nodes.map((n) => ({
      x: n.position.x,
      y: n.position.y,
      w: cardWidth,
      h: heights.get(n.screen.id) ?? n.frameHeight,
    }));
    const findClearGutterY = (x1: number, x2: number, preferredY: number): number => {
      const left = Math.min(x1, x2);
      const right = Math.max(x1, x2);
      // Leave room for the curve at either end of the horizontal segment.
      const radius = 28;
      const obstacles = cardRects.filter((r) => r.x + r.w > left && r.x < right);
      return clearLane(
        preferredY,
        obstacles.map((r) => ({ top: r.y - radius, bottom: r.y + r.h + radius })),
      );
    };
    return layout.links.map((link, edgeIdx) => {
      const a = positions.get(link.source)!;
      const b = positions.get(link.target)!;
      const heightA = cardHeights.get(link.source)!;
      const heightB = cardHeights.get(link.target)!;
      const dx = Math.abs(b.x - a.x);
      const multiColumn = dx > column * 1.1;
      const interveningSibling =
        a.x === b.x &&
        cardRects.some((r) => r.x === a.x && r.y > Math.min(a.y, b.y) && r.y < Math.max(a.y, b.y));
      const anchor = anchors.get(link.source)?.find((x) => x.id === `anchor:${link.target}`);
      const anchorDir = sideOf(link.source, link.target);
      const [out, into]: [Port, Port] = anchor
        ? [
            anchor.exit === "up" ? "top" : "bottom",
            anchorDir < 0 ? "right" : a.x === b.x ? "right" : "left",
          ]
        : interveningSibling
          ? ["right", "right"]
          : a.x === b.x
            ? a.y < b.y
              ? ["bottom", "top"]
              : ["top", "bottom"]
            : a.x < b.x
              ? ["right", "left"]
              : ["left", "right"];
      const sourceNode = layout.nodes.find((n) => n.screen.id === link.source)!;
      const horizontalChrome = cardWidth >= 800 ? 26 : 10;
      const frameWidth = Math.max(1, cardWidth - horizontalChrome);
      const frameX = horizontalChrome / 2;
      const frameY = horizontalChrome / 2;
      const captureFrameHeight = sourceNode.frameHeight * (frameWidth / Math.max(1, contentWidth));
      const source: Point = anchor
        ? {
            x: a.x + frameX + (anchor.box.x + anchor.box.width / 2) * frameWidth,
            y:
              a.y +
              frameY +
              (anchor.exit === "up" ? anchor.box.y : anchor.box.y + anchor.box.height) *
                captureFrameHeight,
          }
        : portPoint(out, a.x, a.y, cardWidth, heightA, "source");
      const target = portPoint(into, b.x, b.y, cardWidth, heightB, "target");
      const trackOffset = ((edgeIdx % 3) - 1) * 18;
      const preferredGutterY = b.y - Math.max(64, Math.round(rowGap * 0.42)) + trackOffset;
      const gutterY = multiColumn
        ? findClearGutterY(
            a.x + (b.x >= a.x ? cardWidth : 0),
            b.x + (b.x >= a.x ? 0 : cardWidth),
            preferredGutterY,
          )
        : preferredGutterY;
      const anchored = anchor
        ? (() => {
            const lift = Math.min(
              rowGap * 0.4,
              liftBase + liftStep * (outRank.get(JSON.stringify([link.source, link.target])) ?? 0),
            );
            return {
              outY: anchor.exit === "up" ? a.y - lift : a.y + heightA + lift,
              sideX: anchorDir > 0 ? a.x + cardWidth : a.x,
            };
          })()
        : undefined;
      const geometry = edgePath({
        source,
        target,
        sourcePort: out,
        targetPort: into,
        anchored,
        multiColumn,
        gutterY,
        colGap,
      });
      const focused = activeFocusId === link.source || activeFocusId === link.target;
      const emphasized = link.origin === "overlay" || Boolean(link.replayVerified);
      const stroke = focused
        ? emphasized
          ? "var(--primary)"
          : "var(--foreground)"
        : emphasized
          ? "var(--primary)"
          : "var(--map-link)";
      const dash =
        link.provenance === "verified" ? undefined : link.provenance === "inferred" ? "2 4" : "5 4";
      const label = link.action?.label
        ? link.action.label
        : link.replayVerified
          ? "Verified"
          : link.provenance === "inferred"
            ? "Inferred"
            : layout.total === 1
              ? "Extracted"
              : undefined;
      const originText =
        link.origin === "overlay"
          ? "Discovered overlay"
          : link.origin === "anchor"
            ? "Discovered anchor"
            : "Discovered link";
      return {
        id: JSON.stringify([link.source, link.target]),
        source: link.source,
        target: link.target,
        path: geometry.path,
        label: label && (focused || layout.total <= 6) ? label : undefined,
        labelPoint: geometry.label,
        above: Boolean(anchor),
        focused,
        stroke,
        strokeWidth: focused ? Math.round(strokeWidth * 1.7) : strokeWidth,
        dash,
        opacity: focused ? 1 : link.origin === "overlay" ? 0.72 : 0.28,
        ariaLabel: link.replayVerified
          ? `Replay-verified transition from ${link.source} to ${link.target}`
          : `${originText} (${link.provenance}) from ${link.source} to ${link.target}, not replay-verified`,
      };
    });
  }, [
    layout,
    anchors,
    heights,
    cardWidth,
    contentWidth,
    column,
    rowGap,
    colGap,
    strokeWidth,
    activeFocusId,
  ]);

  const scene = useMemo<Canvas2DSceneInput>(() => {
    void themeVersion;
    return {
      id: `dui-screen-map:${mode}:${width}`,
      mode: "2d",
      background:
        document.documentElement.dataset.theme === "dark"
          ? "#141414"
          : cssColor("--background", "#f8f8f8"),
      layers: [{ id: mapLayer, name: "Screens" }],
      nodes: layout.nodes.map((placed) =>
        cardHtmlNode(
          placed.screen,
          placed.position,
          cardWidth,
          heights.get(placed.screen.id) ?? placed.frameHeight + 64,
        ),
      ),
    };
  }, [layout, heights, cardWidth, mode, width, themeVersion]);

  useEffect(() => {
    const runtime = runtimeRef.current;
    if (!runtime) return;
    runtime.update(scene);
    runtime.render();
  }, [scene, runtimeVersion]);

  const sceneBounds = useMemo(() => {
    if (!layout.nodes.length) return { minX: 0, minY: 0, maxX: 1, maxY: 1 };
    let minX = Infinity;
    let minY = Infinity;
    let maxX = -Infinity;
    let maxY = -Infinity;
    for (const node of layout.nodes) {
      minX = Math.min(minX, node.position.x);
      minY = Math.min(minY, node.position.y);
      maxX = Math.max(maxX, node.position.x + cardWidth);
      maxY = Math.max(
        maxY,
        node.position.y + (heights.get(node.screen.id) ?? node.frameHeight + 64),
      );
    }
    return { minX, minY, maxX, maxY };
  }, [layout, cardWidth, heights]);

  const fitNow = useCallback(() => {
    const runtime = runtimeRef.current;
    if (!runtime) return;
    const next = fitCamera(runtime, sceneBounds, padding);
    runtime.current.setViewState(next);
    if (!lastFit.current) {
      // Make the initial overview ready with the first fit. Later navigation
      // still waits for the camera to settle before changing tile residency.
      const { width, height } = runtime.canvas.getBoundingClientRect();
      setCamera({ width, height, view: next });
    }
    lastFit.current = next;
  }, [sceneBounds, padding]);

  useEffect(() => {
    const runtime = runtimeRef.current;
    if (!runtime || !layout.nodes.length) return;
    const frame = requestAnimationFrame(() => {
      const current = runtime.current.viewState;
      const previous = lastFit.current;
      if (
        !previous ||
        (Math.abs(current.offset[0] - previous.offset[0]) < 0.5 &&
          Math.abs(current.offset[1] - previous.offset[1]) < 0.5 &&
          Math.abs(current.zoom - previous.zoom) < 0.00001)
      ) {
        fitNow();
      }
    });
    return () => cancelAnimationFrame(frame);
  }, [fitNow, layout.nodes, heights, runtimeVersion]);

  useEffect(() => {
    const runtime = runtimeRef.current;
    const stage = stageRef.current;
    if (!runtime || !stage) return;
    const resize = new ResizeObserver(() => {
      runtime.resize();
      const previous = lastFit.current;
      const current = runtime.current.viewState;
      if (
        previous &&
        Math.abs(current.offset[0] - previous.offset[0]) < 0.5 &&
        Math.abs(current.offset[1] - previous.offset[1]) < 0.5 &&
        Math.abs(current.zoom - previous.zoom) < 0.00001
      ) {
        fitNow();
      }
    });
    resize.observe(stage);
    return () => resize.disconnect();
  }, [fitNow, runtimeVersion]);

  useEffect(() => {
    const runtime = runtimeRef.current;
    const stage = stageRef.current;
    if (!runtime || !stage) return;
    const onWheel = (event: WheelEvent) => {
      event.preventDefault();
      event.stopPropagation();
      const rect = runtime.canvas.getBoundingClientRect();
      const cursor: readonly [number, number] = [
        event.clientX - rect.left,
        event.clientY - rect.top,
      ];
      const unit = event.deltaMode === 1 ? 32 : event.deltaMode === 2 ? rect.height : 1;
      if (event.ctrlKey || event.metaKey) {
        const factor = Math.exp(-event.deltaY * unit * 0.0025);
        runtime.current.setViewState(
          zoomCanvas2DViewAt(
            runtime.current.viewState,
            clampZoom(runtime.current.viewState.zoom * factor),
            cursor,
          ),
        );
      } else {
        runtime.current.setViewState(
          panCanvas2DView(runtime.current.viewState, [
            -event.deltaX * unit * 1.2,
            -event.deltaY * unit * 1.2,
          ]),
        );
      }
    };
    stage.addEventListener("wheel", onWheel, { capture: true, passive: false });
    return () => stage.removeEventListener("wheel", onWheel, { capture: true });
  }, [runtimeVersion]);

  useEffect(() => {
    const runtime = runtimeRef.current;
    if (!runtime) return;
    let down: { x: number; y: number } | null = null;
    const pointFor = (event: PointerEvent | MouseEvent): readonly [number, number] => {
      const rect = runtime.canvas.getBoundingClientRect();
      return [event.clientX - rect.left, event.clientY - rect.top];
    };
    const hitScreen = (event: PointerEvent | MouseEvent): string | null => {
      const hit = runtime.hitTest({ point: pointFor(event) as [number, number] });
      return hit.kind === "node" && hit.nodeId && archive.screens.some((s) => s.id === hit.nodeId)
        ? hit.nodeId
        : null;
    };
    const onPointerMove = (event: PointerEvent) => setHoveredId(hitScreen(event));
    const onPointerDown = (event: PointerEvent) => {
      down = { x: event.clientX, y: event.clientY };
    };
    const onClick = (event: MouseEvent) => {
      if (down && Math.hypot(event.clientX - down.x, event.clientY - down.y) > 6) return;
      const id = hitScreen(event);
      if (id) selectRef.current(id);
      else if (focusActive) onClearSelection?.();
    };
    runtime.canvas.addEventListener("pointermove", onPointerMove);
    runtime.canvas.addEventListener("pointerdown", onPointerDown);
    runtime.canvas.addEventListener("click", onClick);
    return () => {
      runtime.canvas.removeEventListener("pointermove", onPointerMove);
      runtime.canvas.removeEventListener("pointerdown", onPointerDown);
      runtime.canvas.removeEventListener("click", onClick);
    };
  }, [archive.screens, focusActive, onClearSelection, runtimeVersion]);

  useEffect(() => {
    const runtime = runtimeRef.current;
    if (!runtime) return;
    let raf = 0;
    let changedAt = 0;
    let latest: Camera | null = null;
    let moving = false;
    // The canvas is untransformed. A layout read on every animation frame
    // also forces pending preview and inspector layout during input.
    let { width, height } = runtime.canvas.getBoundingClientRect();
    const size = new ResizeObserver(([entry]) => {
      if (!entry) return;
      width = entry.contentRect.width;
      height = entry.contentRect.height;
    });
    size.observe(runtime.canvas);
    const tick = (now: number) => {
      const next: Camera = {
        width,
        height,
        view: runtime.current.viewState,
      };
      const current = latest;
      if (
        !current ||
        current.width !== next.width ||
        current.height !== next.height ||
        current.view.zoom !== next.view.zoom ||
        current.view.offset[0] !== next.view.offset[0] ||
        current.view.offset[1] !== next.view.offset[1]
      ) {
        if (current) prioritizeMapInput();
        applyEdgeCamera(next.view);
        latest = next;
        moving = true;
        changedAt = now;
      } else if (moving && latest && now - changedAt > 90) {
        const settled = latest;
        moving = false;
        setCamera((previous) =>
          previous &&
          previous.width === settled.width &&
          previous.height === settled.height &&
          previous.view.zoom === settled.view.zoom &&
          previous.view.offset[0] === settled.view.offset[0] &&
          previous.view.offset[1] === settled.view.offset[1]
            ? previous
            : settled,
        );
      }
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => {
      size.disconnect();
      cancelAnimationFrame(raf);
    };
  }, [applyEdgeCamera, runtimeVersion]);

  useEffect(() => {
    const onKey = (event: globalThis.KeyboardEvent) => {
      const el = event.target as HTMLElement | null;
      if (
        el &&
        (el.tagName === "INPUT" ||
          el.tagName === "TEXTAREA" ||
          el.tagName === "SELECT" ||
          el.isContentEditable)
      )
        return;
      const runtime = runtimeRef.current;
      if (!runtime) return;
      const viewport = viewportOf(runtime);
      const centre: readonly [number, number] = [viewport.width / 2, viewport.height / 2];
      if (event.key === "+" || event.key === "=") {
        event.preventDefault();
        runtime.current.setViewState(
          zoomCanvas2DViewAt(
            runtime.current.viewState,
            clampZoom(runtime.current.viewState.zoom * 1.2),
            centre,
          ),
        );
      } else if (event.key === "-") {
        event.preventDefault();
        runtime.current.setViewState(
          zoomCanvas2DViewAt(
            runtime.current.viewState,
            clampZoom(runtime.current.viewState.zoom / 1.2),
            centre,
          ),
        );
      } else if (event.key === "0") {
        event.preventDefault();
        const target = layout.nodes.find((n) => n.screen.id === selectedId) ?? layout.nodes[0];
        if (target) {
          const focusH = Math.min(target.frameHeight, 800);
          runtime.current.setViewState({
            offset: [
              viewport.width / 2 - (target.position.x + cardWidth / 2),
              viewport.height / 2 - (target.position.y + focusH / 2),
            ],
            zoom: 1,
          } as Canvas2DViewState);
        }
      } else if (event.key === "!" || (event.shiftKey && event.key === "1")) {
        event.preventDefault();
        fitNow();
      }
    };
    addEventListener("keydown", onKey);
    return () => removeEventListener("keydown", onKey);
  }, [fitNow, layout.nodes, selectedId, cardWidth]);

  return (
    <div
      ref={rootRef}
      className="map-flow-host react-flow"
      data-minimap={desktop && miniMap ? "" : undefined}
      data-edge-focus={edgeFocusActive ? "" : undefined}
      data-node-focus={dimming ? "" : undefined}
      role="presentation"
    >
      <div ref={stageRef} className="denovo-map-stage" aria-label={t.screenMap}>
        <svg
          ref={edgeBackContentRef}
          className="map-edge-layer map-edge-layer-back react-flow__viewport"
          aria-hidden="true"
        >
          <defs>
            <pattern id="dui-map-grid-pattern" patternUnits="userSpaceOnUse" width="20" height="20">
              <circle cx="1" cy="1" r="0.8" fill="var(--map-grid)" />
            </pattern>
            {(
              [
                ["link", "var(--map-link)"],
                ["primary", "var(--primary)"],
                ["foreground", "var(--foreground)"],
              ] as const
            ).map(([name, color]) => (
              <marker
                key={name}
                id={`dui-map-arrow-${name}`}
                markerWidth="16"
                markerHeight="16"
                viewBox="-10 -10 20 20"
                refX="0"
                refY="0"
                orient="auto"
                markerUnits="strokeWidth"
              >
                <polyline
                  points="-5,-4 0,0 -5,4 -5,-4"
                  strokeLinecap="round"
                  strokeLinejoin="round"
                  strokeWidth="1"
                  stroke={color}
                  fill={color}
                />
              </marker>
            ))}
          </defs>
          <g>
            <rect
              x="-100000"
              y="-100000"
              width="200000"
              height="200000"
              fill="url(#dui-map-grid-pattern)"
            />
            {edgeVisuals
              .filter((edge) => !edge.above)
              .map((edge) => (
                <g key={edge.id} className={`react-flow__edge${edge.focused ? " edge-focus" : ""}`}>
                  <path
                    className="react-flow__edge-path"
                    data-source={edge.source}
                    data-target={edge.target}
                    d={edge.path}
                    fill="none"
                    style={{
                      stroke: edge.stroke,
                      strokeWidth: edge.strokeWidth,
                      strokeDasharray: edge.dash,
                      opacity: edge.opacity,
                    }}
                    vectorEffect="non-scaling-stroke"
                    markerEnd={`url(#dui-map-arrow-${edge.stroke === "var(--primary)" ? "primary" : edge.stroke === "var(--foreground)" ? "foreground" : "link"})`}
                  >
                    <title>{edge.ariaLabel}</title>
                  </path>
                </g>
              ))}
          </g>
        </svg>
        <svg
          ref={edgeFrontContentRef}
          className="map-edge-layer map-edge-layer-front"
          aria-hidden="true"
        >
          <g>
            {edgeVisuals
              .filter((edge) => edge.above)
              .map((edge) => (
                <g key={edge.id} className={`react-flow__edge${edge.focused ? " edge-focus" : ""}`}>
                  <path
                    className="react-flow__edge-path"
                    data-source={edge.source}
                    data-target={edge.target}
                    d={edge.path}
                    fill="none"
                    style={{
                      stroke: edge.stroke,
                      strokeWidth: edge.strokeWidth,
                      strokeDasharray: edge.dash,
                      opacity: edge.opacity,
                    }}
                    vectorEffect="non-scaling-stroke"
                    markerEnd={`url(#dui-map-arrow-${edge.stroke === "var(--primary)" ? "primary" : edge.stroke === "var(--foreground)" ? "foreground" : "link"})`}
                  >
                    <title>{edge.ariaLabel}</title>
                  </path>
                </g>
              ))}
          </g>
        </svg>
        <div className="map-edge-label-plane" aria-hidden="true">
          <div ref={edgeLabelContentRef} className="map-edge-label-content">
            {edgeVisuals.map((edge) =>
              edge.label ? (
                <div
                  key={edge.id}
                  className="map-edge-label"
                  style={{
                    transform: `translate(-50%, -50%) translate(${edge.labelPoint.x}px, ${edge.labelPoint.y}px)`,
                    fontSize: `${labelFontSize}px`,
                  }}
                >
                  {edge.label}
                </div>
              ) : null,
            )}
          </div>
        </div>
        <div className="map-card-plane">
          <div ref={cardContentRef} className="map-card-plane-content">
            {layout.nodes.map((placed) => {
              const isSelected = placed.screen.id === selectedId;
              const isRelated = !isSelected && relatedScreens.has(placed.screen.id);
              const navigation =
                !diffActive && edgeStart !== "card"
                  ? modelNavigationNodeIds.get(placed.screen.id)
                  : undefined;
              const screenDiff = diffsByPath?.[placed.screen.path];
              const height = heights.get(placed.screen.id) ?? placed.frameHeight + 64;
              // At overview scale a card occupies only a small tile. Let the
              // compositor reuse its pixels during movement. Do not pin full
              // resolution or distant tiles for the lifetime of the archive.
              const tile =
                camera &&
                Math.max(cardWidth, height) * cameraZoom * devicePixelRatio <= 128 &&
                (placed.position.x + cardWidth) * cameraZoom + camera.view.offset[0] >
                  -camera.width / 2 &&
                placed.position.x * cameraZoom + camera.view.offset[0] < camera.width * 1.5 &&
                (placed.position.y + height) * cameraZoom + camera.view.offset[1] >
                  -camera.height / 2 &&
                placed.position.y * cameraZoom + camera.view.offset[1] < camera.height * 1.5;
              const cell = cardCell(placed.screen, width);
              return (
                <MeasuredCard
                  key={placed.screen.id}
                  position={placed.position}
                  height={height}
                  tile={Boolean(tile)}
                  onCardClick={onCardClick}
                  onCardKeyDown={onCardKeyDown}
                  onCardPointerEnter={onCardPointerEnter}
                  onCardPointerLeave={onCardPointerLeave}
                  id={placed.screen.id}
                  cardWidth={cardWidth}
                  cell={cell}
                  snapshotWanted={wantsSnapshotFrame(
                    cell,
                    screenDiff,
                    camera,
                    cardWidth,
                    placed.position,
                    height,
                  )}
                  small={Boolean(
                    cell?.thumbnail &&
                    !screenDiff &&
                    cardWidth * cameraZoom * devicePixelRatio <= THUMBNAIL_WIDTH,
                  )}
                  selected={isSelected}
                  related={isRelated}
                  anchors={anchors.get(placed.screen.id)}
                  screen={placed.screen}
                  width={width}
                  liveRun={liveRun}
                  sourceModel={sourceModel}
                  modelRenderer={modelRenderer}
                  modelHeight={modelHeight}
                  modelInput={modelInput}
                  sourceInputs={sourceInputs}
                  requestedState={requestedState}
                  onSelectSourceState={onSelectSourceState}
                  dimmed={Boolean(diffActive && !screenDiff)}
                  openComments={openCommentsByPath?.[placed.screen.path] ?? 0}
                  imageUrl={imageUrl}
                  screenDiff={screenDiff}
                  diffVisualMode={diffVisualMode}
                  beforeRunKey={beforeRunKey}
                  afterRunKey={afterRunKey}
                  frameHeight={placed.frameHeight}
                  observeHeight={observeHeight}
                  modelNavigationNodeIds={navigation}
                  onModelAnchors={navigation ? onModelAnchors : undefined}
                />
              );
            })}
          </div>
        </div>
      </div>
      <div className="map-toolbar">
        <div
          className={`react-flow__controls map-canvas-controls ${desktop ? "vertical" : "horizontal"}`}
        >
          <ControlButton
            label={t.zoomIn}
            className="react-flow__controls-zoomin"
            title={`${t.zoomIn} (+)`}
            onClick={() => {
              const runtime = runtimeRef.current;
              if (!runtime) return;
              const viewport = viewportOf(runtime);
              runtime.current.setViewState(
                zoomCanvas2DViewAt(
                  runtime.current.viewState,
                  clampZoom(runtime.current.viewState.zoom * 1.2),
                  [viewport.width / 2, viewport.height / 2],
                ),
              );
            }}
          >
            <Plus aria-hidden="true" />
          </ControlButton>
          <ControlButton
            label={t.zoomOut}
            className="react-flow__controls-zoomout"
            title={`${t.zoomOut} (-)`}
            onClick={() => {
              const runtime = runtimeRef.current;
              if (!runtime) return;
              const viewport = viewportOf(runtime);
              runtime.current.setViewState(
                zoomCanvas2DViewAt(
                  runtime.current.viewState,
                  clampZoom(runtime.current.viewState.zoom / 1.2),
                  [viewport.width / 2, viewport.height / 2],
                ),
              );
            }}
          >
            <Minus aria-hidden="true" />
          </ControlButton>
          <ControlButton
            label={t.fitView}
            className="react-flow__controls-fitview"
            title={`${t.fitView} (!)`}
            onClick={fitNow}
          >
            <Maximize aria-hidden="true" />
          </ControlButton>
          {desktop && (
            <>
              <ControlButton
                label={t.findScreen}
                title={`${t.findScreen} (⌘/Ctrl K)`}
                onClick={openSearch}
              >
                <Search aria-hidden="true" />
              </ControlButton>
              <ControlButton
                label={t.miniMap}
                pressed={miniMap}
                onClick={() => setMiniMap((open) => !open)}
              >
                <MapIcon aria-hidden="true" />
              </ControlButton>
            </>
          )}
          <ControlButton
            label={t.zoomOneToOne}
            title={`${t.zoomOneToOne} (0)`}
            onClick={() => {
              const runtime = runtimeRef.current;
              const target =
                layout.nodes.find((n) => n.screen.id === selectedId) ?? layout.nodes[0];
              if (!runtime || !target) return;
              const viewport = viewportOf(runtime);
              const focusH = Math.min(target.frameHeight, 800);
              runtime.current.setViewState({
                offset: [
                  viewport.width / 2 - (target.position.x + cardWidth / 2),
                  viewport.height / 2 - (target.position.y + focusH / 2),
                ],
                zoom: 1,
              } as Canvas2DViewState);
            }}
          >
            <span className="zoom-1x-label">1:1</span>
          </ControlButton>
        </div>
        {mapOptions}
      </div>
    </div>
  );
}
