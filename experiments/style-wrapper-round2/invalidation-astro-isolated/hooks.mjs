// Restore-control page probe, plus three recordings this comparison needs.
// The gate, the two-frame clock, and the wire snap match
// invalidation-astro-restore-control/hooks.mjs.
// Added: the model URL for the fresh oracle, the renderer-invocation sink,
// and a slice of that sink at the two-frame finish.

export function installSourceModelProbe() {
  function fnv(text) {
    let hash = 2166136261;
    for (let i = 0; i < text.length; i += 1) {
      hash ^= text.charCodeAt(i);
      hash = Math.imul(hash, 16777619);
    }
    return (hash >>> 0).toString(16);
  }

  function snap(entry) {
    return {
      parsedAt: entry.parsedAt,
      parseMs: entry.parseMs,
      kind: entry.kind,
      revision: entry.revision,
      statusRevision: entry.statusRevision,
      baseRevision: entry.baseRevision,
      topBaseRevision: entry.topBaseRevision,
      lane: entry.lane,
      affectedCount: entry.affectedCount,
      affectedHash: entry.affectedHash,
      hasPatch: entry.hasPatch,
      hasGraphPatch: entry.hasGraphPatch,
      hasModel: entry.hasModel,
      watch: entry.watch,
      applyQueuedAt: entry.applyQueuedAt,
      applyReturnedAt: entry.applyReturnedAt,
    };
  }

  function selectedHosts(screenId) {
    return [...document.querySelectorAll(".approximate-model-content")]
      .map((host) => [host, host.closest("[data-id], [data-screen-id], .screen-card, .mobile-deck-card")])
      .filter(([host, card]) => host.shadowRoot && card)
      .filter(([, card]) => {
        const identity =
          card.closest("[data-id]")?.getAttribute("data-id") ??
          card.getAttribute("data-id") ??
          card.dataset.screenId ??
          "";
        return identity === screenId;
      });
  }

  const native = Response.prototype.json;
  const wire = [];
  const renders = [];
  const events = [];
  renders.push = function push(...ids) {
    const at = Date.now();
    for (const id of ids) events.push({ id, at });
    return Array.prototype.push.apply(this, ids);
  };
  globalThis.__wire = wire;
  globalThis.__duiRendered = renders;
  globalThis.__renderEvents = events;
  globalThis.__probeSnap = snap;
  globalThis.__duiRendererInvocations = globalThis.__duiRendererInvocations ?? [];

  Response.prototype.json = function json(...args) {
    const url = String(this.url || "");
    if (!url.includes("/api/source-model")) return native.apply(this, args);
    globalThis.__modelUrl = url;
    const bodyReady = this.text().then((text) => {
      const start = performance.now();
      const doc = JSON.parse(text);
      const affected = Array.isArray(doc.patch?.affectedComponents) ? doc.patch.affectedComponents : null;
      const entry = {
        parsedAt: Date.now(),
        parseMs: performance.now() - start,
        kind: doc.kind ?? null,
        revision: typeof doc.revision === "number" ? doc.revision : null,
        statusRevision: typeof doc.statusRevision === "number" ? doc.statusRevision : null,
        baseRevision: typeof doc.patch?.baseRevision === "number" ? doc.patch.baseRevision : null,
        topBaseRevision: typeof doc.baseRevision === "number" ? doc.baseRevision : null,
        lane: doc.patch?.invalidationLane ?? null,
        affectedCount: affected ? affected.length : null,
        affectedHash: affected ? fnv(affected.join("\n")) : null,
        hasPatch: doc.patch != null,
        hasGraphPatch: doc.graphPatch != null,
        hasModel: doc.model != null,
        watch: doc.watch?.status ?? null,
        applyQueuedAt: null,
        applyReturnedAt: null,
      };
      wire.push(entry);
      return { doc, entry };
    });
    // await calls then(resolve). resolve() queues the poll continuation, which
    // runs applyModelPatch and setState. A microtask queued after that resolve
    // runs when that continuation reaches its next await.
    return {
      then(onFulfilled, onRejected) {
        return bodyReady.then(
          ({ doc, entry }) => {
            entry.applyQueuedAt = Date.now();
            onFulfilled(doc);
            queueMicrotask(() => {
              entry.applyReturnedAt = Date.now();
            });
          },
          (error) => {
            if (onRejected) onRejected(error);
            else throw error;
          },
        );
      },
    };
  };

  globalThis.__probeHeading = (screenId) => {
    const pair = selectedHosts(screenId)[0];
    if (!pair) return "";
    return pair[0].shadowRoot.querySelector("h1, h2")?.textContent ?? "";
  };

  globalThis.__probeVisible = (marker, screenId) => {
    for (const [host, card] of selectedHosts(screenId)) {
      const walker = document.createTreeWalker(host.shadowRoot, NodeFilter.SHOW_TEXT);
      for (let node = walker.nextNode(); node; node = walker.nextNode()) {
        const found = node.data.indexOf(marker);
        if (found < 0 || node.parentElement?.tagName === "STYLE") continue;
        const range = document.createRange();
        range.setStart(node, found);
        range.setEnd(node, found + marker.length);
        const rect = range.getBoundingClientRect();
        if (!(rect.width > 0 && rect.height > 0)) continue;
        const x = rect.x + rect.width * 0.5;
        const y = rect.y + rect.height * 0.5;
        const top = document.elementFromPoint(x, y);
        if (x >= 0 && y >= 0 && x < innerWidth && y < innerHeight && top && card.contains(top)) return true;
      }
    }
    return false;
  };

  globalThis.__armEdit = ({ pendingRestoreAt, marker, screenId, timeout }) => {
    const gap =
      pendingRestoreAt == null ? [] : wire.filter((entry) => entry.parsedAt >= pendingRestoreAt).map(snap);
    const gapRenderIds =
      pendingRestoreAt == null
        ? []
        : events.filter((entry) => entry.at >= pendingRestoreAt).map((entry) => entry.id);
    globalThis.__observers?.forEach((observer) => observer.disconnect());
    globalThis.__observers = [];
    globalThis.__result = null;
    const wireStart = wire.length;
    const renderStart = events.length;
    renders.length = 0;
    const generation = (globalThis.__generation = (globalThis.__generation || 0) + 1);
    globalThis.__arm = { at: Date.now(), wireStart, renderStart };
    let done = false;
    const finish = (visible) => {
      if (done || globalThis.__generation !== generation) return;
      done = true;
      globalThis.__observers.forEach((observer) => observer.disconnect());
      const sink = globalThis.__duiRendererInvocations;
      globalThis.__result = {
        at: Date.now(),
        visible,
        heading: globalThis.__probeHeading(screenId),
        windowResponses: wire.slice(wireStart).map(snap),
        renderIds: events.slice(renderStart).map((entry) => entry.id),
        invocations: Array.isArray(sink) ? sink.slice() : null,
        domAt: null,
      };
      if (Array.isArray(sink)) sink.length = 0;
    };
    const check = () => {
      if (done || globalThis.__generation !== generation) return;
      if (!globalThis.__probeVisible(marker, screenId)) return;
      const dom = Date.now();
      requestAnimationFrame(() =>
        requestAnimationFrame(() => {
          if (globalThis.__generation !== generation) return;
          finish(globalThis.__probeVisible(marker, screenId));
          if (globalThis.__result) globalThis.__result.domAt = dom;
        }),
      );
    };
    for (const [host] of selectedHosts(screenId)) {
      const observer = new MutationObserver(check);
      observer.observe(host.shadowRoot, { subtree: true, childList: true, characterData: true, attributes: true });
      globalThis.__observers.push(observer);
    }
    const tick = () => {
      if (done || globalThis.__generation !== generation) return;
      check();
      requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
    setTimeout(() => finish(false), timeout);
    return { gap, gapRenderIds, armedAt: globalThis.__arm.at };
  };

  globalThis.__restoreReady = (since, screenId) => {
    const applied = wire.some(
      (entry) =>
        entry.parsedAt >= since &&
        entry.applyReturnedAt != null &&
        (entry.kind === "patch" || entry.kind === "snapshot"),
    );
    const heading = globalThis.__probeHeading(screenId);
    const dom =
      heading.includes("Mingalaba") && !heading.includes("Trace") && globalThis.__probeVisible("Mingalaba", screenId);
    return applied && dom;
  };

  globalThis.__restoreEvidence = (since, screenId) => {
    const entry = wire.find(
      (item) =>
        item.parsedAt >= since &&
        item.applyReturnedAt != null &&
        (item.kind === "patch" || item.kind === "snapshot"),
    );
    const heading = globalThis.__probeHeading(screenId);
    const dom =
      heading.includes("Mingalaba") && !heading.includes("Trace") && globalThis.__probeVisible("Mingalaba", screenId);
    return {
      confirmed: Boolean(entry) && dom,
      model: Boolean(entry),
      dom,
      revision: entry?.revision ?? null,
      kind: entry?.kind ?? null,
      lane: entry?.lane ?? null,
      applyReturnedAt: entry?.applyReturnedAt ?? null,
      parsedAt: entry?.parsedAt ?? null,
      heading,
    };
  };
}
