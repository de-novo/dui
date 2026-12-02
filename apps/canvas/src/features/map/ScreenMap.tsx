import {
  Fragment,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent,
  type ReactNode,
} from "react";
import { createPortal } from "react-dom";

import { Maximize, Map as MapIcon, Minus, Plus, Search } from "lucide-react";
import { useI18n } from "../../i18n/LocaleContext";
import { CaptureCard } from "./CaptureCard";
import { clearLane, layoutMap } from "./layout";
import { cardCell, type EdgeStart } from "../../model/selection";
import { anchorsTo, treeCell, type AnchorBox } from "../../model/linkAnchors";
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
import type { Screen, ScreenMap as Archive } from "../../data/overview";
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

type Point = { x: number; y: number };
type SceneNode = NonNullable<Canvas2DSceneInput["nodes"]>[number];
type Camera = { width: number; height: number; view: Canvas2DViewState };

const minMapZoom = 0.02;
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

function alphaColor(color: string, alpha: number): string {
  if (/^#[0-9a-f]{3}$/i.test(color)) {
    color = `#${color[1]}${color[1]}${color[2]}${color[2]}${color[3]}${color[3]}`;
  }
  if (/^#[0-9a-f]{6}$/i.test(color)) {
    return `${color}${Math.round(alpha * 255)
      .toString(16)
      .padStart(2, "0")}`;
  }
  return color;
}

function cssColor(name: string, fallback: string): string {
  if (typeof getComputedStyle !== "function") return fallback;
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim() || fallback;
}

function roundedPolylinePoints(points: Point[], radius = 24): Point[] {
  if (points.length <= 2) return points;
  const out: Point[] = [points[0]];
  for (let i = 1; i < points.length - 1; i += 1) {
    const prev = points[i - 1];
    const curr = points[i];
    const next = points[i + 1];
    const dx1 = curr.x - prev.x;
    const dy1 = curr.y - prev.y;
    const dx2 = next.x - curr.x;
    const dy2 = next.y - curr.y;
    const len1 = Math.hypot(dx1, dy1);
    const len2 = Math.hypot(dx2, dy2);
    if (len1 < 1 || len2 < 1) {
      out.push(curr);
      continue;
    }
    const r = Math.min(radius, len1 / 2, len2 / 2);
    const p1 = { x: curr.x - (dx1 / len1) * r, y: curr.y - (dy1 / len1) * r };
    const p2 = { x: curr.x + (dx2 / len2) * r, y: curr.y + (dy2 / len2) * r };
    out.push(p1);
    // Four small chords approximate the quadratic corner closely enough at map zooms.
    for (const t of [0.25, 0.5, 0.75]) {
      const inv = 1 - t;
      out.push({
        x: inv * inv * p1.x + 2 * inv * t * curr.x + t * t * p2.x,
        y: inv * inv * p1.y + 2 * inv * t * curr.y + t * t * p2.y,
      });
    }
    out.push(p2);
  }
  out.push(points[points.length - 1]);
  return out;
}

function edgePolyline({
  source,
  target,
  anchored,
  multiColumn,
  gutterY,
  colGap,
}: {
  source: Point;
  target: Point;
  anchored?: { outY: number; sideX: number };
  multiColumn: boolean;
  gutterY?: number;
  colGap: number;
}): { points: Point[]; label: Point } {
  if (anchored) {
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
      points: roundedPolylinePoints(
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
      points: roundedPolylinePoints(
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
  // A local smooth-step approximation for adjacent cards. It keeps the same stubbed,
  // orthogonal shape as the previous map while avoiding React Flow geometry helpers.
  const horizontal = Math.abs(target.x - source.x) >= Math.abs(target.y - source.y);
  const offset = Math.min(80, Math.max(36, colGap * 0.28));
  if (horizontal) {
    const dir = target.x >= source.x ? 1 : -1;
    const exitX = source.x + dir * offset;
    const entryX = target.x - dir * offset;
    const midX = (exitX + entryX) / 2;
    return {
      points: roundedPolylinePoints(
        [
          source,
          { x: exitX, y: source.y },
          { x: midX, y: source.y },
          { x: midX, y: target.y },
          { x: entryX, y: target.y },
          target,
        ],
        24,
      ),
      label: { x: midX, y: (source.y + target.y) / 2 },
    };
  }
  const dir = target.y >= source.y ? 1 : -1;
  const exitY = source.y + dir * offset;
  const entryY = target.y - dir * offset;
  const midY = (exitY + entryY) / 2;
  return {
    points: roundedPolylinePoints(
      [
        source,
        { x: source.x, y: exitY },
        { x: source.x, y: midY },
        { x: target.x, y: midY },
        { x: target.x, y: entryY },
        target,
      ],
      24,
    ),
    label: { x: (source.x + target.x) / 2, y: midY },
  };
}

function pointNode(id: string, point: Point): SceneNode {
  return {
    id,
    layerId: mapLayer,
    type: "rect",
    position: [point.x - 0.05, point.y - 0.05],
    rotation: 0,
    scale: [1, 1],
    size: [0.1, 0.1],
    fill: "transparent",
    stroke: null,
    visible: false,
    locked: true,
    metadata: {},
    parentId: null,
  } as SceneNode;
}

function segmentNode(
  id: string,
  sourcePoint: string,
  targetPoint: string,
  color: string,
  width: number,
  lineStyle: "solid" | "dashed" | "dotted",
  arrow: boolean,
  link: { source: string; target: string },
): SceneNode {
  return {
    id,
    layerId: mapLayer,
    type: "edge",
    sourceId: sourcePoint,
    targetId: targetPoint,
    sourcePort: null,
    targetPort: null,
    sourceAnchor: [0, 0],
    targetAnchor: [0, 0],
    curve: "straight",
    routing: "straight",
    avoidObstacles: false,
    obstaclePadding: 0,
    lineStyle,
    stroke: color,
    strokeWidth: width,
    sourceArrow: false,
    targetArrow: arrow,
    visible: true,
    locked: true,
    metadata: { duiSource: link.source, duiTarget: link.target },
    parentId: null,
  } as SceneNode;
}

function labelNode(id: string, point: Point, text: string, color: string, size: number): SceneNode {
  return {
    id,
    layerId: mapLayer,
    type: "text",
    position: [point.x, point.y],
    rotation: 0,
    scale: [1, 1],
    text,
    fontFamily: "system-ui, sans-serif",
    fontSize: size,
    fontWeight: "bold",
    align: "center",
    width: null,
    fill: color,
    visible: true,
    locked: true,
    metadata: {},
    parentId: null,
  } as SceneNode;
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

function MeasuredCard({
  id,
  cardWidth,
  camera,
  position,
  height,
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
  onHeight,
}: {
  id: string;
  cardWidth: number;
  camera: Camera | null;
  position: Point;
  height: number;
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
  onHeight: (id: string, height: number) => void;
}) {
  const root = useRef<HTMLDivElement>(null);
  const cell = cardCell(screen, width);
  const usable = snapshotUsable(cell?.snapshot).show === "snapshot" && !screenDiff;
  const zoom = camera?.view.zoom ?? 1;
  const view = camera?.view;
  const wanted = Boolean(
    usable &&
    view &&
    camera &&
    cardWidth * zoom >= SNAPSHOT_MIN_SCREEN_WIDTH &&
    position.x * zoom + view.offset[0] < camera.width &&
    (position.x + cardWidth) * zoom + view.offset[0] > 0 &&
    position.y * zoom + view.offset[1] < camera.height &&
    (position.y + height) * zoom + view.offset[1] > 0,
  );
  const granted = useSnapshotFrame(id, wanted);
  const small = cardWidth * zoom * devicePixelRatio <= THUMBNAIL_WIDTH;
  const live = liveRun && !screenDiff ? liveCell(screen, cell, width) : undefined;
  const [requested, setRequested] = useState(false);
  const liveFrame = useLiveFrame(liveRun, live, requested);

  useLayoutEffect(() => {
    const element = root.current;
    if (!element) return;
    const outer = element.parentElement;
    outer?.classList.toggle("selected-screen", selected);
    outer?.classList.toggle("related-screen", related);
  }, [selected, related]);

  useLayoutEffect(() => {
    const element = root.current;
    if (!element) return;
    const measure = () => {
      const next = element.getBoundingClientRect().height / Math.max(0.0001, zoom);
      if (Number.isFinite(next) && next > 0) onHeight(id, next);
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, [id, onHeight, zoom]);

  return (
    <div
      ref={root}
      className="denovo-html-scaler"
      style={
        {
          width: cardWidth,
          transform: "scale(var(--dc-html-zoom, 1))",
          transformOrigin: "0 0",
          "--map-guide-unit": `${1 / Math.max(zoom, minMapZoom)}px`,
        } as CSSProperties
      }
    >
      <CaptureCard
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
        openComments={openComments}
        screenDiff={screenDiff}
        diffVisualMode={diffVisualMode}
        beforeRunKey={beforeRunKey}
        afterRunKey={afterRunKey}
      />
    </div>
  );
}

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
  onClick,
  children,
}: {
  label: string;
  title?: string;
  pressed?: boolean;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      className="react-flow__controls-button map-canvas-control"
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
  const runtimeRef = useRef<DenovoCanvas2DRuntime | null>(null);
  const [runtimeVersion, setRuntimeVersion] = useState(0);
  const [miniMap, setMiniMap] = useState(false);
  const [heights, setHeights] = useState<ReadonlyMap<string, number>>(() => new Map());
  const [hoveredId, setHoveredId] = useState<string | null>(null);
  const [camera, setCamera] = useState<Camera | null>(null);
  const [themeVersion, setThemeVersion] = useState(0);
  const [portalElements, setPortalElements] = useState<ReadonlyMap<string, HTMLElement>>(
    () => new Map(),
  );
  const selectRef = useRef(select);
  const lastFit = useRef<Canvas2DViewState | null>(null);
  const expandModelContent = Boolean(sourceModel && modelRenderer);
  const layout = useMemo(
    () => layoutMap(archive, width, mode, heights, expandModelContent),
    [archive, width, mode, heights, expandModelContent],
  );
  const { cardWidth, frameHeight, column, row } = layout.metrics;
  const colGap = column - cardWidth;
  const rowGap = row - frameHeight;
  const strokeWidth = Math.max(2, Math.round(cardWidth / 320));
  const labelFontSize = Math.max(12, Math.round(cardWidth / 48));
  const activeFocusId = hoveredId ?? (focusActive ? selectedId : null);
  const dimming = Boolean(focusActive && selectedId);
  const edgeFocusActive = Boolean(activeFocusId);

  useLayoutEffect(() => {
    selectRef.current = select;
  });

  useEffect(() => {
    const observer = new MutationObserver(() => setThemeVersion((v) => v + 1));
    observer.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ["data-theme"],
    });
    return () => observer.disconnect();
  }, []);

  const onHeight = useCallback((id: string, height: number) => {
    setHeights((previous) => {
      const rounded = Math.round(height * 10) / 10;
      if (Math.abs((previous.get(id) ?? 0) - rounded) < 0.5) return previous;
      const next = new Map(previous);
      next.set(id, rounded);
      return next;
    });
  }, []);

  const renderNode = useCallback((node: { type?: string; id?: string; html?: string }) => {
    if (node.type !== "html" || !node.id) return "";
    const id = node.id;
    const element = document.createElement("div");
    element.className = "react-flow__node denovo-html-node";
    element.dataset.id = id;
    element.tabIndex = 0;
    element.setAttribute("role", "button");
    element.setAttribute("aria-label", node.html ?? id);
    setPortalElements((previous) => {
      const next = new Map(previous);
      next.set(id, element);
      return next;
    });
    return element;
  }, []);

  useEffect(() => {
    const stage = stageRef.current;
    if (!stage) return;
    const runtime = createCanvas(stage, {
      scene: emptyScene,
      renderer: "canvas2d",
      renderNode: renderNode as never,
      canvas2d: {
        navigation: {
          enablePan: true,
          enableZoom: true,
          minZoom: minMapZoom,
          maxZoom: maxMapZoom,
        },
        ...(desktop && miniMap
          ? {
              minimap: {
                position: "top-right",
                width: 180,
                height: 120,
                interactive: true,
              },
            }
          : {}),
      },
      theme: {
        background: "transparent",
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
      setPortalElements(new Map());
    };
  }, [desktop, miniMap, renderNode]);

  const padding = useMemo(
    () => ({
      left: railInset + 18,
      right: 18,
      top: Math.max(48, Math.ceil(topInset) + 18),
      bottom: 18,
    }),
    [railInset, topInset],
  );

  const anchors = useMemo(() => {
    const placed = new Map(layout.nodes.map((n) => [n.screen.id, n]));
    const bySource = new Map<string, CardAnchor[]>();
    if (diffActive || edgeStart === "card") return bySource;
    for (const link of layout.links) {
      const from = placed.get(link.source);
      const to = placed.get(link.target);
      if (!from || !to || link.origin === "overlay") continue;
      const shown = cardCell(from.screen, width);
      if (!shown?.image) continue;
      const [box, ...others] = anchorsTo(
        treeCell(from.screen, shown),
        from.screen.path,
        to.screen.path,
      );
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
  }, [layout, width, diffActive, edgeStart]);

  const scene = useMemo<Canvas2DSceneInput>(() => {
    void themeVersion;
    const positions = new Map(layout.nodes.map((n) => [n.screen.id, n.position]));
    const cardHeights = new Map(
      layout.nodes.map((n) => [n.screen.id, heights.get(n.screen.id) ?? n.frameHeight]),
    );
    const linkColor = cssColor("--map-link", "#717171");
    const primary = cssColor("--primary", "#ef803f");
    const foreground = cssColor("--foreground", "#191919");
    const nodes: SceneNode[] = [];
    const semanticLinks: { source: string; target: string }[] = [];
    const cardRects = layout.nodes.map((n) => ({
      x: n.position.x,
      y: n.position.y,
      w: cardWidth,
      h: heights.get(n.screen.id) ?? n.frameHeight,
    }));
    const findClearGutterY = (x1: number, x2: number, preferredY: number): number => {
      const left = Math.min(x1, x2);
      const right = Math.max(x1, x2);
      const radius = 28;
      const obstacles = cardRects.filter((r) => r.x + r.w > left && r.x < right);
      return clearLane(
        preferredY,
        obstacles.map((r) => ({ top: r.y - radius, bottom: r.y + r.h + radius })),
      );
    };
    const sideOf = (source: string, target: string) =>
      positions.get(target)!.x >= positions.get(source)!.x ? 1 : -1;
    const outRank = new Map<string, number>();
    for (const [source, list] of anchors) {
      for (const anchor of list) {
        const target = anchor.id.slice("anchor:".length);
        const dir = sideOf(source, target);
        const centre = (x: CardAnchor) => x.box.x + x.box.width / 2;
        outRank.set(
          JSON.stringify([source, target]),
          list.filter(
            (other) =>
              other.exit === anchor.exit &&
              sideOf(source, other.id.slice("anchor:".length)) === dir &&
              (centre(other) - centre(anchor)) * dir > 0,
          ).length,
        );
      }
    }

    layout.links.forEach((link, edgeIdx) => {
      const a = positions.get(link.source)!;
      const b = positions.get(link.target)!;
      const heightA = cardHeights.get(link.source)!;
      const heightB = cardHeights.get(link.target)!;
      const anchor = anchors.get(link.source)?.find((x) => x.id === `anchor:${link.target}`);
      const sourceNode = layout.nodes.find((n) => n.screen.id === link.source)!;
      const horizontalChrome = cardWidth >= 800 ? 26 : 10;
      const frameWidth = Math.max(1, cardWidth - horizontalChrome);
      const frameX = horizontalChrome / 2;
      const frameY = horizontalChrome / 2;
      let source: Point;
      if (anchor) {
        source = {
          x: a.x + frameX + (anchor.box.x + anchor.box.width / 2) * frameWidth,
          y:
            a.y +
            frameY +
            (anchor.exit === "up" ? anchor.box.y : anchor.box.y + anchor.box.height) *
              sourceNode.frameHeight,
        };
      } else if (a.x === b.x) {
        source = { x: a.x + cardWidth / 2, y: a.y < b.y ? a.y + heightA : a.y };
      } else {
        source = { x: a.x < b.x ? a.x + cardWidth : a.x, y: a.y + heightA / 2 };
      }
      let target: Point;
      if (anchor) {
        const anchorDir = sideOf(link.source, link.target);
        target =
          anchorDir < 0 || a.x === b.x
            ? { x: b.x + cardWidth, y: b.y + heightB / 2 }
            : { x: b.x, y: b.y + heightB / 2 };
      } else if (a.x === b.x) {
        target = { x: b.x + cardWidth / 2, y: a.y < b.y ? b.y : b.y + heightB };
      } else {
        target = { x: a.x < b.x ? b.x : b.x + cardWidth, y: b.y + heightB / 2 };
      }

      const dx = Math.abs(b.x - a.x);
      const multiColumn = dx > column * 1.1;
      const trackOffset = ((edgeIdx % 3) - 1) * 18;
      const preferredGutterY = b.y - Math.max(64, Math.round(rowGap * 0.42)) + trackOffset;
      const gutterY = multiColumn
        ? findClearGutterY(
            a.x + (b.x >= a.x ? cardWidth : 0),
            b.x + (b.x >= a.x ? 0 : cardWidth),
            preferredGutterY,
          )
        : preferredGutterY;
      const liftBase = Math.max(16, cardWidth / 32);
      const liftStep = Math.max(8, cardWidth / 48);
      const lift = Math.min(
        rowGap * 0.4,
        liftBase + liftStep * (outRank.get(JSON.stringify([link.source, link.target])) ?? 0),
      );
      const anchored = anchor
        ? {
            outY: anchor.exit === "up" ? a.y - lift : a.y + heightA + lift,
            sideX: sideOf(link.source, link.target) > 0 ? a.x + cardWidth : a.x,
          }
        : undefined;
      const geometry = edgePolyline({ source, target, anchored, multiColumn, gutterY, colGap });
      const focused = activeFocusId === link.source || activeFocusId === link.target;
      const emphasized = link.origin === "overlay" || Boolean(link.replayVerified);
      const baseColor = emphasized ? primary : linkColor;
      const focusedColor = emphasized ? primary : foreground;
      const provenanceStyle =
        link.provenance === "inferred"
          ? "dotted"
          : link.provenance === "verified"
            ? "solid"
            : "dashed";
      const baseOpacity =
        edgeFocusActive && !focused ? 0.08 : link.origin === "overlay" ? 0.72 : 0.28;
      const color = alphaColor(focused ? focusedColor : baseColor, focused ? 1 : baseOpacity);
      const widthPx = focused ? Math.round(strokeWidth * 1.7) : strokeWidth;
      const pointIds = geometry.points.map((_, i) => `edge-point:${edgeIdx}:${i}`);
      geometry.points.forEach((point, i) => nodes.push(pointNode(pointIds[i], point)));
      for (let i = 0; i < geometry.points.length - 1; i += 1) {
        nodes.push(
          segmentNode(
            `edge:${edgeIdx}:${i}`,
            pointIds[i],
            pointIds[i + 1],
            color,
            widthPx,
            provenanceStyle,
            i === geometry.points.length - 2,
            link,
          ),
        );
      }
      const label = link.action?.label
        ? link.action.label
        : link.replayVerified
          ? "Verified"
          : link.provenance === "inferred"
            ? "Inferred"
            : layout.total === 1
              ? "Extracted"
              : undefined;
      if (label && (focused || layout.total <= 6)) {
        nodes.push(
          labelNode(`edge-label:${edgeIdx}`, geometry.label, label, foreground, labelFontSize),
        );
      }
      semanticLinks.push({ source: link.source, target: link.target });
    });

    for (const placed of layout.nodes) {
      nodes.push(
        cardHtmlNode(
          placed.screen,
          placed.position,
          cardWidth,
          heights.get(placed.screen.id) ?? placed.frameHeight + 64,
        ),
      );
    }
    return {
      id: `dui-screen-map:${mode}:${width}`,
      mode: "2d",
      background: "transparent",
      layers: [{ id: mapLayer, name: "Screens" }],
      nodes,
    };
  }, [
    layout,
    anchors,
    heights,
    cardWidth,
    column,
    rowGap,
    colGap,
    strokeWidth,
    labelFontSize,
    activeFocusId,
    edgeFocusActive,
    mode,
    width,
    themeVersion,
  ]);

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
    lastFit.current = next;
  }, [sceneBounds, padding]);

  useEffect(() => {
    const runtime = runtimeRef.current;
    if (!runtime || !layout.nodes.length) return;
    const measured = layout.nodes.every((n) => heights.has(n.screen.id));
    if (!measured && heights.size > 0) return;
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
    const tick = (now: number) => {
      const rect = runtime.canvas.getBoundingClientRect();
      const next: Camera = {
        width: rect.width,
        height: rect.height,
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
        latest = next;
        changedAt = now;
      } else if (latest && now - changedAt > 90) {
        const settled = latest;
        latest = null;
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
    return () => cancelAnimationFrame(raf);
  }, [runtimeVersion]);

  function handleKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key !== "Enter" && event.key !== " ") return;
    const node = (event.target as Element | null)?.closest?.(".react-flow__node");
    const id = node?.getAttribute("data-id");
    if (id && archive.screens.some((s) => s.id === id)) {
      event.preventDefault();
      select(id, node);
    }
  }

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
      data-edge-focus={edgeFocusActive ? "" : undefined}
      data-node-focus={dimming ? "" : undefined}
      onKeyDown={handleKeyDown}
      role="presentation"
    >
      <div ref={stageRef} className="denovo-map-stage" aria-label={t.screenMap} />
      {layout.nodes.map((placed) => {
        const element = portalElements.get(placed.screen.id);
        if (!element) return null;
        const isSelected = placed.screen.id === selectedId;
        const isRelated = Boolean(
          dimming &&
          !isSelected &&
          layout.links.some(
            (link) =>
              (link.source === selectedId && link.target === placed.screen.id) ||
              (link.target === selectedId && link.source === placed.screen.id),
          ),
        );
        const screenDiff = diffsByPath?.[placed.screen.path];
        return createPortal(
          <MeasuredCard
            id={placed.screen.id}
            cardWidth={cardWidth}
            camera={camera}
            position={placed.position}
            height={heights.get(placed.screen.id) ?? placed.frameHeight + 64}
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
            onHeight={onHeight}
          />,
          element,
          placed.screen.id,
        );
      })}
      <div className="map-toolbar">
        <div
          className={`react-flow__controls map-canvas-controls ${desktop ? "vertical" : "horizontal"}`}
        >
          <ControlButton
            label={t.zoomIn}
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
          <ControlButton label={t.fitView} title={`${t.fitView} (!)`} onClick={fitNow}>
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
