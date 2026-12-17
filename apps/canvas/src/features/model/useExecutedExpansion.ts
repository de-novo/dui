import { createContext, useContext, useEffect, useRef, useState } from "react";
import { pollDelay, scheduleExecution } from "./executionQueue";
import { sourceModelApiUrl } from "../../data/archiveUrls";
import type { Model } from "./modelDocument";
import { decodeExecution, type ExecutedExpansion } from "./executionStatus";

export type { ExecutedExpansion } from "./executionStatus";

/** Whether this viewer may schedule browserless execution. Static Pages archives cannot. */
export const ExecutionEnabledContext = createContext(true);
/** The hot source-model revision. Execution results are valid only for this exact revision. */
export const SourceModelRevisionContext = createContext(0);

type ResultForKey = {
  key: string;
  value: ExecutedExpansion;
};

export { executionRouteForScreen } from "./executionRoute";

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
  selected = false,
}: {
  runKey?: string;
  component?: string;
  route?: string;
  width: number;
  height?: number;
  state?: string | null;
  sourceModel?: Model;
  selected?: boolean;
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

  // Priority can change without cancelling a running job or losing its result.
  const priority = useRef(selected);
  useEffect(() => {
    priority.current = selected;
    if (selected) scheduleExecution.reprioritize();
  }, [selected]);

  useEffect(() => {
    if (!executable || !runKey || !component) return;
    const controller = new AbortController();
    const { signal } = controller;
    const params = new URLSearchParams({
      execute: "1",
      revision: String(revision),
      component,
      width: String(width),
    });
    if (route) params.set("route", route);
    if (height && Number.isFinite(height) && height > 0) params.set("height", String(height));
    if (state) params.set("state", state);
    const url = sourceModelApiUrl(runKey) + "&" + params;
    const enqueue = () =>
      scheduleExecution({ signal, selected: () => priority.current, run: poll });
    async function poll() {
      while (!signal.aborted) {
        try {
          const response = await fetch(priority.current ? url : url + "&background=1", {
            cache: "no-store",
            signal: AbortSignal.any([signal, AbortSignal.timeout(15000)]),
          });
          const next: ExecutedExpansion = response.ok
            ? decodeExecution(await response.json(), revision)
            : { status: "unavailable", reason: "execution-endpoint-" + response.status };
          if (signal.aborted) return;
          if (next.status !== "pending") {
            setStored({ key: requestKey, value: next });
            return;
          }
          // Keep the static view. Identical replies must not redraw it.
          setStored((previous) =>
            previous?.key === requestKey &&
            previous.value.status === "pending" &&
            previous.value.reason === next.reason &&
            previous.value.language === next.language &&
            previous.value.languageSource === next.languageSource &&
            !previous.value.model &&
            !next.model
              ? previous
              : { key: requestKey, value: next },
          );
          await pollDelay(signal, 350);
        } catch {
          // A disconnected endpoint must not monopolize a reservation.
          if (!signal.aborted) void pollDelay(signal, 500).then(enqueue);
          return;
        }
      }
    }
    enqueue();
    return () => controller.abort();
  }, [executable, runKey, component, route, width, height, state, revision, requestKey]);

  if (!executionEnabled) {
    return { status: "disabled", reason: "execution-disabled-by-static-export" };
  }
  if (!runKey || !component || !sourceModel || !Number.isFinite(width) || width <= 0) {
    return { status: "unavailable", reason: "execution-input-unavailable" };
  }
  return stored?.key === requestKey ? stored.value : { status: "pending" };
}
