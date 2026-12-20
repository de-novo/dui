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
  const map = document.querySelector("textarea");
  map.setAttribute("aria-label", "Screen map. Use arrows to select a screen, slash to search.");
  document.querySelector("canvas").setAttribute("aria-label", "Screen map");

  let composition;
  let selection;
  function filter(text) {
    dispatch("filter", text);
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
    if (event.key === "/" && event.target !== search) {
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

  function sync() {
    const state = JSON.parse(root.dataset.duiGpui);
    if (!state.ready) {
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
    inspector.hidden = !next?.source && !next?.text;
    if (inspector.hidden) selection = undefined;
    else if (selection?.source !== next.source || selection?.text !== next.text) {
      selection = next;
      field.options[0].disabled = !next.source;
      field.options[1].disabled = !next.text;
      field.value = next.text ? "text" : "source";
      showValue();
    }
    const message = [
      next?.name,
      next?.error,
      state.visible + " of " + state.cards + " screens",
      state.theme + " theme",
      viewport.textContent,
      state.activeProject,
      next?.state,
      next?.overlay,
      state.tab,
    ].filter(Boolean).join(", ");
    if (message !== status.textContent) status.textContent = message;
  }
  window.__duiGpuiDispatch = (command, val = "") => dispatch(String(command), String(val));
  new MutationObserver(sync).observe(root, { attributeFilter: ["data-dui-gpui"] });
  sync();
}
