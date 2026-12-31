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
  let selection;
  let state = {};
  function showValue() {
    value.value = selection?.[field.value] ?? "";
    value.setAttribute("aria-label", field.value === "text" ? "Selected node text" : "Source location");
  }
  function sync() {
    state = JSON.parse(root.dataset.duiGpui);
    root.style.setProperty("--rail", (state.railWidth ?? 48) + "px");
    root.dataset.focused = String(state.selected != null);
    if (!state.ready) {
      inspector.hidden = true;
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
  }
  new MutationObserver(sync).observe(root, { attributeFilter: ["data-dui-gpui"] });
  sync();
}
