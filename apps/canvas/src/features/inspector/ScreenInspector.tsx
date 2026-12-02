import { snapshotUsable, useSnapshotShown } from "../map/snapshotSlots";
import { ArrowDownLeft, ArrowUpRight, X } from "lucide-react";
import { lazy, Suspense, useMemo, useState, type KeyboardEvent, type RefObject } from "react";
import { ResponsivePreview } from "./ResponsivePreview";
import { WidthPreview } from "./WidthPreview";
import { widthPreviewSources } from "../../model/widthPreview";
import { SourcePreviewPanel } from "../../components/SourcePreviewPanel";
import { NativeSourceEvidence } from "../../components/NativeSourceEvidence";
import { CaptureStatus } from "../../components/ui/CaptureStatus";
import { Button } from "../../components/ui/button";
import { archiveFileUrl, diffOverlayUrl } from "../../data/archiveUrls";
import type { Cell, Screen, ScreenMap } from "../../data/overview";
import type { Run } from "../../data/run";
import { useI18n } from "../../i18n/LocaleContext";
import type { ScreenCanvasDiff } from "../../model/canvasDiff";
import type { Model } from "../model/modelDocument";
import type { SourceInputs } from "../model/sourceInputs";
import { SourceStatePicker } from "../model/StatePicker";
import { screenConnections, stateKeyFor } from "../../model/selection";
import { routeName } from "../map/CaptureCard";
import { inspectAlignmentSeries } from "../../model/layoutGuides";
import { CommentPanel } from "./CommentPanel";
const ElementInspector = lazy(() =>
  import("./ElementInspector").then((m) => ({ default: m.ElementInspector })),
);

function cellLabel(
  cell: Cell,
  multipleStates: boolean,
  index: number,
  stateLabel: (n: number) => string,
): string | null {
  const parts: string[] = [];
  if (cell.locale) parts.push(cell.locale);
  if (multipleStates) {
    if (cell.scenario && cell.scenario !== "default" && !cell.scenario.startsWith("link-")) {
      parts.push(cell.scenario);
    } else if (!cell.locale) {
      parts.push(stateLabel(index + 1));
    }
  }
  return parts.length > 0 ? parts.join(" · ") : null;
}

export function ScreenInspector({
  archive,
  run,
  screen,
  width,
  widths,
  locale,
  locales,
  cells,
  cell,
  stateParam,
  sourceModel,
  sourceInputs,
  onSelectSourceState,
  dismissRef,
  onKeyDown,
  onClose,
  onSelectWidth,
  onSelectLocale,
  onSelectState,
  onSelectScreen,
  screenDiff,
  beforeRunKey,
}: {
  archive: ScreenMap;
  run: Run;
  screen?: Screen;
  width: number;
  widths: number[];
  locale: string | null;
  locales: string[];
  cells: Cell[];
  cell?: Cell;
  stateParam: string | null;
  sourceModel?: Model;
  sourceInputs?: SourceInputs;
  onSelectSourceState?: (state: string) => void;
  dismissRef: RefObject<HTMLButtonElement | null>;
  onKeyDown: (event: KeyboardEvent) => void;
  onClose: () => void;
  onSelectWidth: (width: number) => void;
  onSelectLocale: (locale: string | null) => void;
  onSelectState: (stateKey: string, width?: number) => void;
  onSelectScreen: (screenId: string) => void;
  screenDiff?: ScreenCanvasDiff;
  beforeRunKey?: string;
}) {
  const { t } = useI18n();
  const [frames, setFrames] = useState(false);
  const [guides, setGuides] = useState(false);
  const reports = useMemo(
    () => (guides && screen ? inspectAlignmentSeries(screen.cells) : null),
    [guides, screen],
  );
  const connections = screen ? screenConnections(archive, screen.id) : [];
  const rawScreenCells = screen?.cells ?? [];
  const screenCells =
    locale === null ? rawScreenCells : rawScreenCells.filter((c) => c.locale === locale);
  const title = screen
    ? (screen.nativeSource?.name ?? screen.name ?? routeName(screen.path))
    : t.screenUnavailable;
  const showFullPath = Boolean(screen && title !== screen.path);
  const widthsOnScreen = new Set(screenCells.map((c) => c.width)).size;
  const multipleStatesPerWidth = screenCells.length > widthsOnScreen;
  const evidence = cell?.screenEvidence;
  // Which of the capture's two forms the map card shows (docs/en/web-viewer.md#html-cards).
  const snapshotShown = useSnapshotShown(screen?.id);
  const percent = (value: number) => `${(value * 100).toFixed(2)} %`;
  const usable = snapshotUsable(cell?.snapshot);
  const widthSources = widthPreviewSources(rawScreenCells, cell);
  // A project that can run renders the screen from source (Responsive preview's live session).
  const liveCell =
    run.responsiveAvailable && !screen?.nativeSource && cell?.state && cell.scenario !== "live"
      ? { state: cell.state, width: cell.width }
      : undefined;
  const cardSourceText =
    cell && !cell.image && run.responsiveAvailable && !screen?.nativeSource
      ? t.liveCardShown
      : snapshotShown && cell?.snapshot?.fidelity !== undefined
        ? t.snapshotShown(percent(cell.snapshot.fidelity))
        : usable.show === "snapshot"
          ? t.pngZoomIn
          : usable.why === "fidelity"
            ? t.pngFidelity(percent(cell?.snapshot?.fidelity ?? 0))
            : usable.why === "unmeasured"
              ? t.pngUnmeasured
              : t.pngNoSnapshot;
  const matchLabel = (value?: boolean) =>
    value === undefined ? t.notObserved : value ? t.matched : t.unmatched;
  const audit = cell?.localeAudit;
  const hasLocaleIssues = Boolean(
    audit && (audit.missingKeys.length > 0 || audit.overflows.length > 0 || audit.rtlMismatch),
  );

  return (
    <aside className="inspector glass-panel" aria-label={t.screenDetails}>
      <div className="panel-title">
        <div className="panel-heading">
          <h2>{title}</h2>
          {showFullPath && screen && <code className="route-path">{screen.path}</code>}
          {cell?.redirectedTo && (
            <code className="route-path">
              {screen?.path} → {cell.redirectedTo}
            </code>
          )}
          <p className="origin-meta">{t.archive}</p>
        </div>
        <Button
          aria-label={t.backToOverview}
          title={t.backToOverview}
          variant="ghost"
          size="icon"
          ref={dismissRef}
          onKeyDown={onKeyDown}
          onClick={onClose}
        >
          <X aria-hidden="true" />
        </Button>
      </div>

      {run.responsiveAvailable &&
        !screen?.nativeSource &&
        cell?.state &&
        cell.scenario !== "live" && (
          <ResponsivePreview
            key={JSON.stringify([run.key, cell.state, cell.width])}
            run={run.key}
            cell={{ state: cell.state, width: cell.width }}
          />
        )}
      {(widthSources.length > 0 || liveCell) && cell && (
        <WidthPreview
          key={JSON.stringify([run.key, screen?.id, cell.state, cell.width])}
          runKey={run.key}
          sources={widthSources}
          width={cell.width}
          live={liveCell}
        />
      )}
      {screen?.nativeSource && !screen.sourcePreview && (
        <NativeSourceEvidence
          source={screen.nativeSource}
          sourceOnly={rawScreenCells.length === 0}
        />
      )}

      {screen?.sourceLocation && (
        <div className="native-source-evidence">
          <span>
            {t.sourceDeclaration}
            {rawScreenCells.length === 0 && (
              <>
                {" "}
                ·{" "}
                <span className="capture-status" data-status="unverified">
                  {t.unverified}
                </span>
              </>
            )}
          </span>
          <code>
            {screen.sourceLocation.file}
            {screen.sourceLocation.line === undefined ? "" : ":" + screen.sourceLocation.line}
          </code>
          {screen.component && <code>{screen.component}</code>}
        </div>
      )}

      {screen?.component && sourceModel && sourceInputs && onSelectSourceState && (
        <section
          className="inspector-section inspector-state-section"
          aria-label={t.sourceStateLabel}
        >
          <h3>{t.sourceStateLabel}</h3>
          <SourceStatePicker
            model={sourceModel}
            inputs={sourceInputs}
            component={screen.component}
            requestedState={stateParam}
            screenName={title}
            onSelect={onSelectSourceState}
            fill
          />
        </section>
      )}

      {screen?.sourcePreview && (
        <SourcePreviewPanel
          key={JSON.stringify([run.key, screen.id])}
          preview={screen.sourcePreview}
        />
      )}

      {screenDiff && (
        <section className="inspector-diff-section" aria-label={t.diffTitle}>
          <div className="inspector-diff-header">
            <span className={`diff-badge diff-badge-${screenDiff.kind}`}>
              {screenDiff.kind === "added"
                ? t.diffAdded
                : screenDiff.kind === "removed"
                  ? t.diffRemoved
                  : t.diffChanged}
            </span>
            {screenDiff.maxDiffRatio !== null && screenDiff.maxDiffRatio > 0 && (
              <span className="inspector-diff-ratio">
                {(screenDiff.maxDiffRatio * 100).toFixed(1)}% px
              </span>
            )}
          </div>
          <div className="inspector-diff-previews">
            {screenDiff.beforeImage && beforeRunKey && (
              <figure>
                <figcaption>{t.beforeLabel}</figcaption>
                <img
                  alt={t.beforeLabel}
                  src={archiveFileUrl(screenDiff.beforeImage, beforeRunKey)}
                />
              </figure>
            )}
            {screenDiff.afterImage && (
              <figure>
                <figcaption>{t.afterLabel}</figcaption>
                <img alt={t.afterLabel} src={archiveFileUrl(screenDiff.afterImage, run.key)} />
              </figure>
            )}
            {screenDiff.overlayImage && (
              <figure>
                <figcaption>{t.pixelDiffOverlay}</figcaption>
                <img alt={t.pixelDiffOverlay} src={diffOverlayUrl(screenDiff.overlayImage)} />
              </figure>
            )}
          </div>
          {screenDiff.renderDiff && screenDiff.renderDiff.changes.length > 0 && (
            <ul className="inspector-render-changes">
              {screenDiff.renderDiff.changes.slice(0, 8).map((chg) => (
                <li key={`${chg.kind}:${chg.id}`} className={`render-change-${chg.kind}`}>
                  <span>{chg.summary}</span>
                </li>
              ))}
            </ul>
          )}
          {screenDiff.renderDiff?.visualOnly && (
            <p className="inspector-visual-only">{t.canvasDiffVisualOnly}</p>
          )}
        </section>
      )}

      {locales.length > 1 && (
        <label>
          {t.localeFilter}
          <select
            aria-label={t.localeFilter}
            onKeyDown={onKeyDown}
            value={locale ?? ""}
            onChange={(e) => onSelectLocale(e.target.value || null)}
          >
            <option value="">{t.allLocales}</option>
            {locales.map((loc) => (
              <option key={loc} value={loc}>
                {loc}
              </option>
            ))}
          </select>
        </label>
      )}

      {widths.length > 0 && (!screen || (screenCells.length === 0 && !screen.nativeSource)) && (
        <label>
          {t.width}
          <select
            onKeyDown={onKeyDown}
            value={width}
            onChange={(e) => onSelectWidth(Number(e.target.value))}
          >
            {widths.map((w) => (
              <option key={w} value={w}>
                {w} px
              </option>
            ))}
          </select>
        </label>
      )}

      {screen && screenCells.length > 0 && (
        <section className="inspector-section" aria-label={t.statesAndWidths}>
          <h3>{multipleStatesPerWidth ? t.statesAndWidths : t.widths}</h3>
          <ul className="cell-matrix">
            {screenCells.map((entry, index) => {
              const widthCells = screenCells.filter((c) => c.width === entry.width);
              const localIndex = widthCells.indexOf(entry);
              const entryKey = stateKeyFor(widthCells, localIndex);
              const active = entry === cell;
              const changeCount = reports?.get(entry)?.changes.length ?? 0;
              const subtitle = cellLabel(entry, widthCells.length > 1, localIndex, t.stateLabel);
              return (
                <li key={`${entry.width}-${entry.locale ?? ""}-${entry.state ?? index}`}>
                  <button
                    type="button"
                    className={"cell-row" + (active ? " active" : "")}
                    aria-current={active ? "true" : undefined}
                    onKeyDown={onKeyDown}
                    onClick={() => onSelectState(entryKey, entry.width)}
                  >
                    <span className="cell-row-title">
                      <strong>{entry.width} px</strong>
                      {changeCount > 0 && <span>{t.alignmentChanges(changeCount)}</span>}
                      {subtitle && <span>{subtitle}</span>}
                    </span>
                    <span className="cell-row-status">
                      <CaptureStatus cell={entry} />
                      {!entry.image && <span className="missing-image-tag">{t.noImage}</span>}
                    </span>
                  </button>
                </li>
              );
            })}
          </ul>
        </section>
      )}

      {evidence && (
        <details className="readonly-disclosure link-details-disclosure" open>
          <summary>
            {t.screenEvidence} · {evidence.screenStatus === "verified" ? t.verified : t.unverified}
          </summary>
          <ul className="readonly-list">
            <li className="link-evidence-item">
              <code className="selector-evidence">
                {evidence.requestedPath} → {evidence.observedPath ?? t.notObserved}
              </code>
              <span>
                {matchLabel(evidence.routeMatches)} · HTTP{" "}
                {evidence.documentStatus ?? t.notObserved}
              </span>
            </li>
            {evidence.canonicalPath && (
              <li className="link-evidence-item">
                <span>rel="canonical" · {matchLabel(evidence.canonicalMatches)}</span>
                <code className="selector-evidence">{evidence.canonicalPath}</code>
              </li>
            )}
            {evidence.heading && (
              <li className="link-evidence-item">
                {t.observedHeading} · {evidence.heading}
              </li>
            )}
            <li className="link-evidence-item">
              <span>
                {evidence.selectorSource === "project" ? t.projectReady : t.documentReady} ·{" "}
                {matchLabel(evidence.selectorMatched)}
              </span>
              <code className="selector-evidence">{evidence.selector}</code>
              {evidence.selectorSource === "project" && (
                <span>
                  {t.visibility} · {matchLabel(evidence.selectorVisible)}
                </span>
              )}
              {evidence.settled === false && <span>{t.didNotSettle}</span>}
              {evidence.selectorSource === "default" && <span>{t.noScreenCondition}</span>}
            </li>
            {cell?.image && (
              <li className="link-evidence-item" data-card-source>
                <span>{cardSourceText}</span>
                {cell.snapshot && cell.snapshot.omitted > 0 && (
                  <span>{t.snapshotOmitted(cell.snapshot.omitted)}</span>
                )}
              </li>
            )}
          </ul>
        </details>
      )}

      {cell?.image && cell.renderTree && cell.renderTree.length > 0 && (
        <Suspense fallback={<output>{t.loadingMap}</output>}>
          <ElementInspector
            key={JSON.stringify([
              run.key,
              cell.path,
              cell.width,
              cell.scenario,
              cell.state,
              cell.locale,
              cell.image,
              stateParam,
            ])}
            cell={cell}
            frames={frames}
            guides={guides}
            toggleFrames={() => setFrames((value) => !value)}
            toggleGuides={() => setGuides((value) => !value)}
            report={reports?.get(cell)}
            imageUrl={archiveFileUrl(cell.image, run.key)}
          />
        </Suspense>
      )}

      {hasLocaleIssues && audit && (
        <details className="readonly-disclosure link-details-disclosure" open>
          <summary>{t.localeIssues}</summary>
          <ul className="readonly-list">
            {audit.missingKeys.length > 0 && (
              <li className="link-evidence-item">
                <span>{t.missingKeysLabel(audit.missingKeys)}</span>
              </li>
            )}
            {audit.overflows.map((ov) => (
              <li key={ov.selector} className="link-evidence-item">
                <span>{t.overflowLabel(ov.selector)}</span>
                <code className="selector-evidence">
                  {ov.scrollWidth} / {ov.clientWidth} px
                </code>
              </li>
            ))}
            {audit.rtlMismatch && (
              <li className="link-evidence-item">
                <span>{t.rtlMismatchLabel(audit.rtlMismatch.observed)}</span>
              </li>
            )}
          </ul>
        </details>
      )}

      {cell && !cell.image && (
        <output className="missing-capture-box">
          <strong>{t.imageUnavailable}</strong>
          <p className="capture-meta">
            {stateParam !== null && !cell ? t.stateUnavailable : <CaptureStatus cell={cell} />}
          </p>
        </output>
      )}

      {stateParam !== null && !cell && cells.length > 0 && (
        <output className="missing-capture-box">
          <strong>{t.stateUnavailable}</strong>
        </output>
      )}

      {connections.length > 0 && (
        <section className="inspector-section" aria-label={t.links}>
          <h3>{t.links}</h3>
          <ul className="link-evidence-list">
            {connections.map(({ direction, screen: partner, link }) => {
              const badge =
                link.provenance === "verified"
                  ? t.edgeVerified
                  : link.provenance === "inferred"
                    ? t.edgeInferred
                    : t.edgeExtracted;
              return (
                <li key={`${direction}-${partner.id}`}>
                  <button
                    type="button"
                    className="cell-row link-row"
                    data-edge-provenance={link.provenance}
                    data-edge-verified={String(link.replayVerified)}
                    onKeyDown={onKeyDown}
                    onClick={() => onSelectScreen(partner.id)}
                  >
                    <span className="link-row-target">
                      {direction === "outgoing" ? (
                        <ArrowUpRight aria-hidden="true" />
                      ) : (
                        <ArrowDownLeft aria-hidden="true" />
                      )}
                      <span className="link-route">{partner.path}</span>
                    </span>
                    <span className="link-row-state">{badge}</span>
                  </button>
                </li>
              );
            })}
          </ul>
          <details className="readonly-disclosure link-details-disclosure">
            <summary>{t.linkEvidence}</summary>
            <ul className="readonly-list">
              {connections.map(({ direction, screen: partner, link }) => {
                const widths = link.confirmedWidths?.length
                  ? link.confirmedWidths
                  : link.observedWidths;
                return (
                  <li key={`${direction}-${partner.id}`} className="link-evidence-item">
                    <strong>{partner.path}</strong>
                    <span>
                      {link.action?.label ? `${link.action.label} · ` : ""}
                      {link.origin === "anchor" ? t.domAnchor : (link.origin ?? t.observedAnchor)}
                      {widths?.length ? ` · ${widths.join(", ")} px` : ""} ·{" "}
                      {link.replayVerified ? t.replayVerifiedLabel : t.notReplayVerified}
                    </span>
                    {link.selector && <code className="selector-evidence">{link.selector}</code>}
                    {link.failedWidths &&
                      Object.entries(link.failedWidths).map(([w, reason]) => (
                        <code key={w} className="selector-evidence">
                          {w} px: {reason}
                        </code>
                      ))}
                  </li>
                );
              })}
            </ul>
          </details>
        </section>
      )}
      {screen && (
        <CommentPanel
          run={run}
          screen={screen}
          cell={cell}
          outgoingTargets={connections
            .filter((c) => c.direction === "outgoing")
            .map((c) => c.screen.path)}
          onKeyDown={onKeyDown}
        />
      )}
    </aside>
  );
}
