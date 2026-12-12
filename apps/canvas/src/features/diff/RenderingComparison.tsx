import { useEffect, useState } from "react";
import { Columns2, ExternalLink, Monitor, Smartphone } from "lucide-react";
import { Button } from "../../components/ui/button";
import { archiveFileUrl } from "../../data/archiveUrls";
import type { Comparison } from "../../data/comparison";
import type { Run } from "../../data/run";
import { useI18n } from "../../i18n/LocaleContext";

function Capture({
  run,
  file,
  label,
  width,
  height,
}: {
  run: Run;
  file: string;
  label: string;
  width: number;
  height: number;
}) {
  const { t } = useI18n();
  const [status, setStatus] = useState<"loading" | "ready" | "failed">("loading");
  const url = archiveFileUrl(file, run.key);
  return (
    <figure className="diff-figure" aria-busy={status === "loading"}>
      {status === "failed" ? (
        <output>
          {label} · {t.imageFailed}
        </output>
      ) : (
        <a
          href={url}
          target="_blank"
          rel="noreferrer"
          aria-label={label + " · " + width + " × " + height + " · " + t.enlargeCapture}
        >
          <span className="capture-heading">
            {label}{" "}
            <span>
              {t.enlargeCapture} <ExternalLink aria-hidden="true" />
            </span>
          </span>
          {status === "loading" && <output>{t.loadingDiff}</output>}
          <img
            src={url}
            width={width}
            height={height}
            alt={label + " · " + run.project}
            onLoad={() => setStatus("ready")}
            onError={() => setStatus("failed")}
          />
        </a>
      )}
    </figure>
  );
}

export default function RenderingComparison({
  run,
  runs,
  comparison: c,
}: {
  run: Run;
  runs: Run[];
  comparison: Comparison;
}) {
  const { t, locale } = useI18n();
  const [search, setSearch] = useState(location.search);
  useEffect(() => {
    const pop = () => setSearch(location.search);
    addEventListener("popstate", pop);
    return () => removeEventListener("popstate", pop);
  }, []);
  const params = new URLSearchParams(search);
  const preferred =
    Number(params.get("width")) || (matchMedia("(max-width: 768px)").matches ? 390 : 1440);
  const frame = c.frames.find((f) => f.width === preferred) ?? c.frames[0];
  if (!frame) return <output>{t.diffFailed}</output>;
  const { width, height, reconstruction: r } = frame;
  const percent = new Intl.NumberFormat(locale, { style: "percent", maximumFractionDigits: 2 });
  const number = new Intl.NumberFormat(locale);
  const comparisons = runs.filter((other) => other.comparison);
  const map =
    runs.find((other) => !other.comparisonOnly && other.key === run.key) ??
    runs.find((other) => !other.comparisonOnly);
  const changeWidth = (value: number) => {
    params.set("width", String(value));
    history.pushState(null, "", "?" + params.toString());
    setSearch(location.search);
  };
  const stats = r
    ? ([
        [t.modelScreens, r.sourceScreens],
        [t.modelComponents, r.sourceComponents],
        [t.modelSlots, r.sourceSlots],
        [t.unresolvedNodes, r.unresolved],
        [t.unknownReads, r.unknownLayoutReads],
        [t.placeholderNodes, r.placeholders],
      ] as const)
    : [];
  return (
    <section className="diff-workspace comparison" aria-label={t.renderComparison}>
      <header className="diff-toolbar glass-panel">
        <h1 className="diff-toolbar-title">
          <Columns2 className="diff-title-icon" aria-hidden="true" />
          {t.renderComparison}
        </h1>
        <label className="diff-picker">
          <span className="sr-only">{t.project}</span>
          <select
            value={run.key}
            aria-label={t.project}
            onChange={(e) => {
              params.set("run", e.target.value);
              params.set("view", "compare");
              location.search = params.toString();
            }}
          >
            {comparisons.map((other) => (
              <option key={other.key} value={other.key}>
                {other.comparison?.name}
              </option>
            ))}
          </select>
        </label>
        <fieldset className="comparison-widths" aria-label={t.comparisonWidth}>
          {c.frames.map((f) => (
            <Button
              key={f.width}
              variant={width === f.width ? "default" : "ghost"}
              type="button"
              aria-pressed={width === f.width}
              onClick={() => {
                if (width !== f.width) changeWidth(f.width);
              }}
            >
              {f.width < 768 ? (
                <Smartphone data-icon="inline-start" aria-hidden="true" />
              ) : (
                <Monitor data-icon="inline-start" aria-hidden="true" />
              )}
              {f.width} × {f.height}
            </Button>
          ))}
        </fieldset>
        {map && (
          <a className="comparison-link" href={"?run=" + encodeURIComponent(map.key)}>
            {map === run ? t.demoMap : t.backToArchive}
          </a>
        )}
      </header>
      <div className="comparison-summary" aria-live="polite">
        <h2>
          {c.name} <code>{c.route}</code>
        </h2>
        <span>{c.stack}</span>
        {r && (r.unknownLayoutReads > 0 || r.placeholders > 0) && <span>{t.partialRender}</span>}
        {r ? (
          <strong>
            {t.pixelDelta} · {percent.format(r.changedPixels / (width * height))}
          </strong>
        ) : (
          <strong>{t.unrenderable}</strong>
        )}
      </div>
      <div className="diff-visual-grid comparison-pair" key={width}>
        <Capture
          run={run}
          file={frame.original}
          label={t.originalScreen}
          width={width}
          height={height}
        />
        {r ? (
          <Capture
            run={run}
            file={r.image}
            label={r.mode === "execute" ? t.reconstructedScreen : t.staticReconstruction}
            width={width}
            height={height}
          />
        ) : (
          <output className="diff-state-box glass-panel">
            {t.unavailableRender} <code>{frame.reason}</code>
          </output>
        )}
      </div>
      <div className="comparison-facts glass-panel">
        <h2>{t.analysisDetails}</h2>
        {r && (
          <dl>
            {stats.map(([label, value]) => (
              <div key={label}>
                <dt>{label}</dt>
                <dd>{number.format(value)}</dd>
              </div>
            ))}
          </dl>
        )}
        <p>
          {r && t.pixelNote} {t.comparisonLimit}
        </p>
        <footer>
          <a
            href={"https://github.com/" + c.project + "/tree/" + c.commit}
            target="_blank"
            rel="noreferrer"
          >
            {c.project} · {c.commit.slice(0, 8)} <ExternalLink aria-hidden="true" />
          </a>
          <a href={archiveFileUrl("comparison.json", run.key)}>
            {t.comparisonBuild} · {frame.buildSha256.slice(0, 8)}
          </a>
          <a href={archiveFileUrl("LICENSE", run.key)}>MIT</a>
        </footer>
      </div>
    </section>
  );
}
