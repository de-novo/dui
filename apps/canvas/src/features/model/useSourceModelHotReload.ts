import { useEffect, useState } from "react";
import { sourceModelApiUrl } from "../../data/archiveUrls";
import type { ScreenMap } from "../../data/overview";
import type { Model } from "./modelDocument";
import { applyHotUpdate, type LiveModel } from "./hotReload";

type HotState = { archive: ScreenMap; model?: Model; revision: number };

function sleep(ms: number) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

/** Subscribe to the embedded server's in-memory source-model overlay. Archive files themselves
 * are never rewritten; static Pages exports simply do not expose this endpoint and keep the
 * frozen archived model.
 */
export function useSourceModelHotReload(
  runKey: string,
  initialArchive: ScreenMap,
  initialModel: Model | undefined,
  enabled: boolean,
): HotState {
  const [state, setState] = useState<HotState>({
    archive: initialArchive,
    model: initialModel,
    revision: 0,
  });
  useEffect(() => {
    if (!enabled || !initialModel) return;
    let stopped = false;
    // The archive already supplies revision zero, including the screen graph.
    let current: LiveModel = { archive: initialArchive, model: initialModel, revision: 0 };
    let statusRevision = 0;
    let recover = false;
    const controller = new AbortController();

    async function poll() {
      let retry = 0;
      while (!stopped) {
        try {
          const params = recover
            ? ""
            : `&revision=${current.revision}&statusRevision=${statusRevision}&wait=1`;
          const response = await fetch(`${sourceModelApiUrl(runKey)}${params}`, {
            cache: "no-store",
            signal: controller.signal,
          });
          if (!response.ok || stopped) return;
          const raw = await response.json();
          if (stopped || typeof raw?.revision !== "number") return;
          const next = applyHotUpdate(current, raw);
          if (!next) {
            if (recover) return;
            recover = true;
            continue;
          }
          recover = false;
          statusRevision = typeof raw.statusRevision === "number" ? raw.statusRevision : 0;
          if (next !== current) {
            current = next;
            setState(current);
          }
          retry = 0;
        } catch {
          if (stopped) return;
          retry = Math.min(retry + 1, 4);
          await sleep(250 * retry);
        }
      }
    }
    void poll();
    return () => {
      stopped = true;
      controller.abort();
    };
  }, [runKey, initialArchive, initialModel, enabled]);
  return state;
}
