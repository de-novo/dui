// Application inputs consumed by the official TypeScript compiler.
pub const REACT: &str = r#"declare namespace JSX { interface IntrinsicElements { [elem: string]: any; } }
export function useState<T>(initial: T): [T, (v: T) => void];"#;
pub const INK: &str = r#"export function useInput(handler: (input: string) => void): void;
export function useFocus(): { isFocused: boolean };"#;
pub const NATIVE: &str = r#"export function Modal(props: { visible?: boolean; children?: any }): any;
export function Switch(props: { value?: boolean }): any;
export function useColorScheme(): "light" | "dark";"#;
pub const ROUTER: &str =
    r#"export function useLocalSearchParams<T extends Record<string, string>>(): T;"#;
pub const SCREENS: &str = r#"import { useState } from "react";
import { useInput } from "ink";
import { Modal, Switch, useColorScheme } from "react-native";
import { useLocalSearchParams } from "expo-router";

type TuiPane = "overview" | "logs";

export function InkDashboard() {
  const [pane, setPane] = useState<TuiPane>("overview");
  useInput((ch) => {
    if (ch === "l") setPane("logs");
  });
  return pane === "overview" ? <div /> : <section />;
}

export function MobileCheckout() {
  const [open] = useState<boolean>(false);
  const [enabled] = useState<boolean>(true);
  const params = useLocalSearchParams<{ plan: "free" | "pro" }>();
  const scheme = useColorScheme();
  return (
    <Modal visible={open}>
      <Switch value={enabled} />
      <span>{params.plan}{scheme}</span>
    </Modal>
  );
}
"#;
pub const PANEL: &str = r#"import { useState } from "react";

export function Panel() {
  const [open, setOpen] = useState<boolean>(false);
  return <button onClick={() => setOpen(!open)}>{open ? "close" : "open"}</button>;
}
"#;
