import { createContext, useContext, useState } from "react";
import { createStore, useStore } from "zustand";
const Mode = createContext(null);
function Frame({ name, children }) {
  const [store] = useState(() => createStore()(() => ({ name })));
  return <Mode.Provider value={store}>{children}</Mode.Provider>;
}
function Reader() {
  const mode = useStore(useContext(Mode), (s) => s.name);
  return <strong>{mode}</strong>;
}
declare function usePanelInputs(): { tone: string; badge: string; children: string };
declare function usePanelOverrides(): { tone: string };
function Panel({ tone, badge, footer, children }) {
  return (
    <section>
      <p>{tone}</p>
      <p>{badge}</p>
      <p>{footer}</p>
      {children}
    </section>
  );
}
function SourcePanel() {
  const data = usePanelInputs();
  const overrides = usePanelOverrides();
  return (
    <Panel tone="initial-tone" badge="initial-badge" {...data} {...overrides} footer="final-footer">
      <span>Authored child</span>
    </Panel>
  );
}
export function ScopeProbe() {
  return (
    <Frame name="outer-scope">
      <Reader />
      <Frame name="inner-scope">
        <Reader />
      </Frame>
      <Reader />
      <SourcePanel />
    </Frame>
  );
}
