import { createContext, useContext, useEffect, useState } from "react";
import { sourceModelApiUrl } from "../../data/archiveUrls";
import { decodeTrustedModel, type Model } from "./modelDocument";

/** Whether this viewer may schedule browserless execution. Static Pages archives cannot. */
export const ExecutionEnabledContext = createContext(true);
/** The hot source-model revision. Execution results are valid only for this exact revision. */
export const SourceModelRevisionContext = createContext(0);

export type ExecutedExpansion = {
  status: "pending" | "executed" | "execution-failed" | "disabled" | "unavailable";
  reason?: string;
  /** Screen verification of an executed result, e.g. `unverified (layout-read-unknown)`. */
  verification?: { status: "unverified"; reason: string };
  language?: string;
  languageSource?: string;
  model?: Model;
};

type ResultForKey = {
  key: string;
  value: ExecutedExpansion;
};

/** The concrete route declared for this exact viewer screen, when the frozen/hot model proves it. */
export function executionRouteForScreen(
  sourceModel: Model | undefined,
  screen: { id: string; path: string; component?: string },
): string | undefined {
  if (!sourceModel || !screen.component) return undefined;
  const screens = sourceModel.screens ?? [];
  const byId = screens.filter(
    (candidate) => candidate.id === screen.id && candidate.component === screen.component,
  );
  if (byId.length === 1 && typeof byId[0].route === "string" && byId[0].route) {
    return byId[0].route;
  }
  if (
    screen.path.startsWith("/") &&
    screens.some(
      (candidate) => candidate.component === screen.component && candidate.route === screen.path,
    )
  ) {
    return screen.path;
  }
  return undefined;
}

/**
 * Poll one background browserless expansion. The hook deliberately returns no replacement
 * while the job is pending: callers keep painting their already available static expansion.
 */
export function useExecutedExpansion({
  runKey,
  component,
  route,
  width,
  height,
  state,
  sourceModel,
}: {
  runKey?: string;
  component?: string;
  route?: string;
  width: number;
  height?: number;
  state?: string | null;
  sourceModel?: Model;
}): ExecutedExpansion {
  const executionEnabled = useContext(ExecutionEnabledContext);
  const revision = useContext(SourceModelRevisionContext);
  const executable = Boolean(
    executionEnabled && runKey && component && sourceModel && Number.isFinite(width) && width > 0,
  );
  const requestKey = JSON.stringify([
    runKey,
    component,
    route ?? null,
    width,
    height ?? null,
    state ?? null,
    revision,
  ]);
  const [stored, setStored] = useState<ResultForKey | null>(null);

  useEffect(() => {
    if (!executable) return;
    const executionRunKey = runKey!;
    const executionComponent = component!;
    let stopped = false;
    let timer: number | undefined;
    const controller = new AbortController();

    async function pollOnce() {
      if (stopped) return;
      try {
        const params = new URLSearchParams({
          execute: "1",
          revision: String(revision),
          component: executionComponent,
          width: String(width),
        });
        if (route) params.set("route", route);
        if (height && Number.isFinite(height) && height > 0) {
          params.set("height", String(height));
        }
        if (state) params.set("state", state);
        const response = await fetch(`${sourceModelApiUrl(executionRunKey)}&${params}`, {
          cache: "no-store",
          signal: controller.signal,
        });
        if (!response.ok) {
          if (!stopped) {
            setStored({
              key: requestKey,
              value: {
                status: "unavailable",
                reason: `execution-endpoint-${response.status}`,
              },
            });
          }
          return;
        }
        const raw = await response.json();
        const execution = raw?.execution;
        if (!execution || typeof execution.status !== "string") {
          if (!stopped) {
            setStored({
              key: requestKey,
              value: { status: "unavailable", reason: "execution-response-invalid" },
            });
          }
          return;
        }
        const terminal =
          execution.status === "executed" ||
          execution.status === "execution-failed" ||
          execution.status === "disabled";
        const next: ExecutedExpansion = {
          status:
            execution.status === "executed"
              ? "executed"
              : execution.status === "execution-failed"
                ? "execution-failed"
                : execution.status === "disabled"
                  ? "disabled"
                  : "pending",
          reason: typeof execution.reason === "string" ? execution.reason : undefined,
          verification:
            execution.verification?.status === "unverified" &&
            typeof execution.verification.reason === "string"
              ? { status: "unverified", reason: execution.verification.reason }
              : undefined,
          language: typeof execution.language === "string" ? execution.language : undefined,
          languageSource:
            typeof execution.languageSource === "string" ? execution.languageSource : undefined,
        };
        if (raw.model) {
          try {
            next.model = decodeTrustedModel(raw.model);
          } catch {
            next.model = undefined;
            if (terminal) {
              next.status = "unavailable";
              next.reason = "execution-output-invalid";
            }
          }
        }
        if (!stopped) setStored({ key: requestKey, value: next });
        if (!terminal && !stopped) {
          timer = window.setTimeout(() => void pollOnce(), 350);
        }
      } catch {
        if (!stopped && !controller.signal.aborted) {
          timer = window.setTimeout(() => void pollOnce(), 500);
        }
      }
    }

    void pollOnce();
    return () => {
      stopped = true;
      controller.abort();
      if (timer !== undefined) window.clearTimeout(timer);
    };
  }, [executable, runKey, component, route, width, height, state, revision, requestKey]);

  if (!executionEnabled) {
    return { status: "disabled", reason: "execution-disabled-by-static-export" };
  }
  if (!runKey || !component || !sourceModel || !Number.isFinite(width) || width <= 0) {
    return { status: "unavailable", reason: "execution-input-unavailable" };
  }
  return stored?.key === requestKey ? stored.value : { status: "pending" };
}
