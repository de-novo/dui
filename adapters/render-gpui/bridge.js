// GPUI 0.3 forwards web pointers as touches, but its gesture recognizer tracks
// only the first touch. Leave single-finger taps and scrolls with GPUI.
function connectPinch(canvas) {
  const touches = new Map();
  let pinch;
  let cancel;
  function distance(a, b) {
    return Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY);
  }
  function cancelTouch(a) {
    cancel = new PointerEvent("pointercancel", {
      view: window,
      pointerId: a.pointerId,
      pointerType: "touch",
      clientX: a.clientX,
      clientY: a.clientY,
    });
    canvas.dispatchEvent(cancel);
    cancel = undefined;
  }
  function pointer(event) {
    if (event === cancel || event.pointerType !== "touch") return;
    const id = event.pointerId;
    if (event.type === "pointerdown") {
      touches.set(id, event);
      if (touches.size === 1) return;
      // Direct touch gets implicit capture. Request it explicitly only where
      // needed, as inactive pointer IDs can no longer be captured.
      if (event.isTrusted && !canvas.hasPointerCapture(id)) {
        try {
          canvas.setPointerCapture(id);
        } catch (error) {
          if (error.name !== "NotFoundError") throw error;
          touches.delete(id);
          return;
        }
      }
      if (!pinch) {
        const [a, b] = touches.values();
        pinch = {
          clientX: (a.clientX + b.clientX) / 2,
          clientY: (a.clientY + b.clientY) / 2,
          span: distance(a, b),
        };
        // Clear GPUI's pending tap or pan before taking over both pointers.
        cancelTouch(a);
      } else {
        pinch.span = 0;
      }
    } else if (!touches.has(id)) {
      return;
    } else if (event.type === "pointermove") {
      touches.set(id, event);
      if (!pinch) return;
      if (touches.size === 2) {
        const [a, b] = touches.values();
        const span = distance(a, b);
        if (span > 0 && pinch.span > 0) {
          // Invert the map's exp(-deltaY * 0.002) wheel scale. Keep the initial
          // midpoint fixed as browsers deliver each finger's movement separately.
          // The wheel listener clamps each exponent to [-1, 1].
          const exponent = Math.log(span / pinch.span);
          const steps = Math.ceil(Math.abs(exponent));
          for (let i = 0; i < steps; i++) {
            canvas.dispatchEvent(
              new WheelEvent("wheel", {
                // GPUI reads offsetX/Y. Without a view, Chromium 158 divides
                // synthetic event offsets by the device scale a second time.
                view: window,
                clientX: pinch.clientX,
                clientY: pinch.clientY,
                deltaY: -exponent / steps / 0.002,
                cancelable: true,
              }),
            );
          }
        }
        pinch.span = span;
      }
    } else {
      if (!pinch && event.type === "lostpointercapture") cancelTouch(touches.get(id));
      touches.delete(id);
      if (!pinch) return;
      // Swallow the remaining finger until release, even after cancellation.
      if (!touches.size) pinch = undefined;
      else pinch.span = 0;
    }
    event.preventDefault();
    event.stopImmediatePropagation();
  }
  for (const type of [
    "pointerdown",
    "pointermove",
    "pointerup",
    "pointercancel",
    "lostpointercapture",
  ])
    canvas.addEventListener(type, pointer, true);
}

// The canvas owns the map and inspector. Native controls own editing, selection
// and the virtual keyboard. Never replace an active composition with a repaint.
export function connect(dispatch) {
  const root = document.documentElement;
  const search = document.querySelector("#find");
  const viewport = document.querySelector("#viewport");
  const theme = document.querySelector("#theme");
  const inspector = document.querySelector("#selection");
  const field = document.querySelector("#field");
  const value = document.querySelector("#value");
  const status = document.querySelector("#status");
  const composer = document.querySelector("#composer");
  const threads = document.querySelector("#threads");
  const thread = document.querySelector("#thread");
  const resolve = document.querySelector("#resolve");
  const comment = document.querySelector("#comment");
  const send = document.querySelector("#send");
  const reload = document.querySelector("#reload");
  const map = document.querySelector("textarea");
  map.setAttribute("aria-label", "Screen map. Use arrows to select a screen, slash to search.");
  const canvas = document.querySelector("canvas");
  connectPinch(canvas);
  canvas.setAttribute("aria-label", "Screen map");

  let composition;
  let commentComposing = false;
  let selection;
  let state = {};
  let notice = "";
  let noticeTimer;
  function filter(text) {
    dispatch("filter", text);
  }
  function announce(text) {
    notice = text;
    clearTimeout(noticeTimer);
    noticeTimer = setTimeout(() => {
      notice = "";
      sync();
    }, 6000);
    sync();
  }
  search.addEventListener("compositionstart", () => {
    composition = {
      before: search.value.slice(0, search.selectionStart),
      after: search.value.slice(search.selectionEnd),
    };
  });
  search.addEventListener("compositionupdate", (event) => {
    if (composition) filter(composition.before + event.data + composition.after);
  });
  search.addEventListener("compositionend", () => {
    composition = undefined;
    filter(search.value);
  });
  search.addEventListener("input", () => filter(search.value));
  document.addEventListener("keydown", (event) => {
    if (event.isComposing || composition || event.ctrlKey || event.metaKey || event.altKey) return;
    // Keep Tab in the GPUI inspector while the canvas owns keyboard input.
    // Escape closes the inspector and restores native traversal.
    if (event.key === "Tab" && state.tab === "inspect" && state.selected != null &&
        (state.slotDetails?.length || state.lists?.length || state.states?.length || state.overlays?.length) &&
        (event.target === map || event.target === document.body || event.target.matches?.("canvas"))) {
      event.preventDefault();
      return;
    }
    // Other native fields keep every key, including "/" and digits.
    const editing = event.target !== search && event.target.matches?.("input, select");
    if (editing) {
      if (event.key !== "Escape" || commentComposing) return;
      map.focus();
    } else if (event.key === "/" && event.target !== search) {
      search.focus();
      search.select();
    } else if (event.target === search && ["Escape", "Enter"].includes(event.key)) {
      if (event.key === "Escape") {
        search.value = "";
        filter("");
      }
      map.focus();
    } else {
      return;
    }
    event.preventDefault();
    event.stopPropagation();
  }, true);
  for (const button of [theme, viewport]) {
    button.onclick = (event) => {
      dispatch(button.id, "");
      if (event.detail) map.focus();
    };
  }

  function showValue() {
    value.value = selection?.[field.value] ?? "";
    value.setAttribute("aria-label", field.value === "text" ? "Selected node text" : "Source location");
  }
  field.onchange = showValue;
  value.onfocus = () => value.select();
  document.querySelector("#copy").onclick = async () => {
    value.focus();
    value.select();
    try {
      await navigator.clipboard.writeText(value.value);
      status.textContent = "Copied";
    } catch {
      status.textContent = "Text selected. Use the system copy command.";
    }
  };

  // Live review comments exist only on `dui open`. The manifest marks those runs
  // `writableComments`; static hosts never set it, so they send no API requests.
  let commentsText;
  let busy = false;
  async function refreshComments(run) {
    const response = await fetch("/api/comments?run=" + encodeURIComponent(run), {
      cache: "no-store",
    });
    if (!response.ok) throw Error("HTTP " + response.status);
    const text = await response.text();
    if (run !== state.activeProject || text === commentsText) return;
    commentsText = text;
    dispatch("comments", text);
  }
  async function writeComment(body) {
    const response = await fetch("/api/comments", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(body),
    });
    if (!response.ok) throw Error("HTTP " + response.status);
    await refreshComments(state.activeProject);
  }
  async function addComment() {
    const text = comment.value.trim();
    const route = state.selection?.route;
    if (busy || commentComposing || !text || !route || !state.writableComments) return;
    busy = true;
    send.disabled = true;
    try {
      await writeComment({
        op: "add",
        run: state.activeProject,
        author: "reviewer",
        body: text,
        target: { kind: "screen", path: route },
      });
      comment.value = "";
      announce("Comment added on " + route);
    } catch (error) {
      announce("Comment not saved: " + error.message);
    } finally {
      busy = false;
      send.disabled = false;
    }
  }
  comment.addEventListener("compositionstart", () => (commentComposing = true));
  comment.addEventListener("compositionend", () => (commentComposing = false));
  comment.addEventListener("keydown", (event) => {
    // Enter that commits a Hangul syllable must not also send the comment.
    if (event.key !== "Enter" || event.isComposing || event.keyCode === 229 || commentComposing)
      return;
    event.preventDefault();
    addComment();
  });
  send.onclick = addComment;
  function currentThread() {
    return state.screenThreads?.find((item) => item.id === thread.value);
  }
  function showThread() {
    const item = currentThread();
    resolve.textContent = item?.status === "resolved" ? "Reopen" : "Resolve";
    resolve.setAttribute("aria-label", resolve.textContent + " selected comment");
  }
  thread.onchange = showThread;
  resolve.onclick = async () => {
    const item = currentThread();
    if (busy || !item || !state.writableComments) return;
    busy = true;
    resolve.disabled = true;
    const op = item.status === "resolved" ? "reopen" : "resolve";
    try {
      await writeComment({ op, id: item.id });
      announce("Comment " + (op === "resolve" ? "resolved" : "reopened"));
    } catch (error) {
      announce("Comment not updated: " + error.message);
    } finally {
      busy = false;
      resolve.disabled = false;
    }
  };
  function showThreads() {
    const items = state.screenThreads ?? [];
    threads.hidden = !items.length;
    const keep = thread.value;
    const labels = items.map(
      (item) => item.status + " · " + item.author + ": " + item.body.slice(0, 60),
    );
    const current = [...thread.options].map((option) => option.value + "\n" + option.text);
    const next = items.map((item, i) => item.id + "\n" + labels[i]);
    if (current.join("\0") !== next.join("\0")) {
      thread.replaceChildren(
        ...items.map((item, i) => new Option(labels[i], item.id, false, item.id === keep)),
      );
    }
    showThread();
  }

  // `dui open` lists newly saved runs in runs.json. Poll it while the tab is
  // visible and offer a reload; also pick up comments added from the CLI or MCP.
  let pollTimer;
  let runsSignature;
  async function signature() {
    const response = await fetch("/archive/runs.json", { cache: "no-store" });
    if (!response.ok) throw Error("HTTP " + response.status);
    const runs = await response.json();
    const list = Array.isArray(runs) ? runs : (runs.runs ?? runs.projects ?? []);
    return list.map((run) => [run.key ?? run.id, run.version, run.archive].join(":")).join("|");
  }
  async function poll() {
    if (document.visibilityState !== "visible" || busy) return;
    try {
      const next = await signature();
      runsSignature ??= next;
      if (next !== runsSignature && reload.hidden) {
        reload.hidden = false;
        announce("Archive updated. Reload to open the new run.");
      }
      if (state.writableComments) await refreshComments(state.activeProject);
    } catch {
      // The server stopped; keep the last view.
    }
  }
  function startLive() {
    if (pollTimer) return;
    signature().then((text) => (runsSignature ??= text), () => {});
    pollTimer = setInterval(poll, 4000);
  }
  reload.onclick = () => location.reload();

  function sync() {
    state = JSON.parse(root.dataset.duiGpui);
    root.style.setProperty("--rail", (state.railWidth ?? 48) + "px");
    root.dataset.focused = String(state.selected != null);
    if (!state.ready) {
      inspector.hidden = true;
      composer.hidden = true;
      status.textContent = state.error ?? "Loading map";
      return;
    }
    document.querySelector("#tools").hidden = false;
    root.dataset.theme = state.theme;
    if (document.activeElement !== search && search.value !== state.filter) search.value = state.filter;
    const dimensions = state.viewport.join("×");
    if (viewport.textContent !== dimensions) viewport.textContent = dimensions;
    viewport.setAttribute("aria-label", "Switch viewport. Current " + viewport.textContent);
    theme.textContent = state.theme === "dark" ? "Light" : "Dark";
    theme.setAttribute("aria-label", "Switch to " + theme.textContent + " theme");
    const next = state.selection;
    inspector.hidden = !state.inspectorOpen || (!next?.source && !next?.text);
    if (inspector.hidden) selection = undefined;
    else if (selection?.source !== next.source || selection?.text !== next.text) {
      selection = next;
      field.options[0].disabled = !next.source;
      field.options[1].disabled = !next.text;
      field.value = next.text ? "text" : "source";
      showValue();
    }
    if (state.writableComments) startLive();
    const commenting = Boolean(state.inspectorOpen && state.writableComments && next?.route && state.tab === "comments");
    if (composer.hidden === commenting) {
      if (!commenting && composer.contains(document.activeElement)) map.focus();
      composer.hidden = !commenting;
    }
    if (commenting) {
      comment.setAttribute("aria-label", "New comment on " + (next.name || next.route));
      showThreads();
    }
    const message = [
      notice,
      reload.hidden || notice.startsWith("Archive updated") ? "" : "Archive updated",
      next?.name,
      next?.error,
      state.visible + " of " + state.cards + " screens",
      state.theme + " theme",
      viewport.textContent,
      state.activeProject,
      next?.state,
      next?.overlay,
      state.activeValueSet ? "set " + state.activeValueSet : "",
      state.tab,
      state.tab === "comments" && next ? state.screenComments + " comments on this screen" : "",
    ].filter(Boolean).join(", ");
    if (message !== status.textContent) status.textContent = message;
  }
  window.__duiGpuiDispatch = (command, val = "") => dispatch(String(command), String(val));
  new MutationObserver(sync).observe(root, { attributeFilter: ["data-dui-gpui"] });
  sync();
}
