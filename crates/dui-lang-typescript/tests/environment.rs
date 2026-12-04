use dui_core::source_model::{self as m, EnvironmentFact, Expr, Node};
use std::path::Path;

fn expressions_in_node<'a>(node: &'a Node, out: &mut Vec<&'a Expr>) {
    for child in node.children() {
        expressions_in_node(child, out);
    }
    match node {
        Node::Element(element) => {
            for expr in element.props.values() {
                out.push(expr);
            }
        }
        Node::Text(text) => out.extend(text.parts.iter()),
        Node::Instance(instance) => {
            for expr in instance.props.values() {
                out.push(expr);
            }
        }
        Node::Branch(branch) => out.push(&branch.on),
        Node::Invoke(invoke) => {
            out.push(&invoke.callee);
            out.extend(invoke.arguments.iter());
        }
        Node::CreateElement(create) => {
            for expr in create.props.values() {
                out.push(expr);
            }
        }
        Node::Fragment(_)
        | Node::Layer(_)
        | Node::List(_)
        | Node::Outlet(_)
        | Node::RenderFunction(_)
        | Node::Placeholder(_) => {}
    }
}

#[test]
fn navigator_and_intl_language_reads_become_environment_facts() {
    let fixture = tempfile::tempdir().expect("temporary fixture");
    std::fs::write(
        fixture.path().join("App.tsx"),
        r#"
export default function App() {
  const language = navigator.language;
  const languages = window.navigator.languages;
  const intl = Intl.DateTimeFormat().resolvedOptions().locale;
  return <div>{language}{languages[0]}{intl}</div>
}
"#,
    )
    .expect("write fixture");
    let model =
        dui_lang_typescript::extract(fixture.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    let mut expressions = Vec::new();
    expressions_in_node(&app.root, &mut expressions);
    let count = |fact| {
        expressions
            .iter()
            .filter(|expr| matches!(expr, Expr::Environment { fact: found, resource: None } if *found == fact))
            .count()
    };
    assert_eq!(count(EnvironmentFact::Language), 2, "{expressions:#?}");
    assert!(
        expressions.iter().any(|expr| {
            matches!(
                expr,
                Expr::Index { object, .. }
                    if matches!(
                        &**object,
                        Expr::Environment {
                            fact: EnvironmentFact::Languages,
                            resource: None,
                        }
                    )
            )
        }),
        "{expressions:#?}"
    );
}

#[test]
fn shadowed_navigator_is_not_an_environment_fact() {
    let fixture = tempfile::tempdir().expect("temporary fixture");
    std::fs::write(
        fixture.path().join("App.tsx"),
        r#"
export default function App({navigator}: {navigator: {language: string}}) {
  return <div>{navigator.language}</div>
}
"#,
    )
    .expect("write fixture");
    let model =
        dui_lang_typescript::extract(fixture.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    let serialized = serde_json::to_value(&model).expect("serialize");
    assert!(!serialized.to_string().contains("\"kind\":\"environment\""));
}

#[test]
fn named_lazy_state_initializer_reaches_navigator_language() {
    let fixture = tempfile::tempdir().expect("temporary fixture");
    std::fs::write(
        fixture.path().join("App.tsx"),
        r#"
import { useState } from "react";
function initialUiLocale() {
  const fromQuery = new URLSearchParams(location.search).get("uiLang");
  if (fromQuery) return fromQuery;
  const saved = localStorage.getItem("uiLocale");
  if (saved) return saved;
  return navigator.language;
}
export default function App() {
  const [locale] = useState(initialUiLocale);
  return <div>{locale}</div>
}
"#,
    )
    .expect("write fixture");
    let model =
        dui_lang_typescript::extract(fixture.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    let serialized = serde_json::to_value(&model).expect("serialize").to_string();
    assert!(serialized.contains("\"fact\":\"language\""), "{serialized}");
    assert!(serialized.contains("location.search"), "{serialized}");
    assert!(serialized.contains("localStorage.getItem"), "{serialized}");
}

#[test]
fn provider_state_initializes_catalog_lookup_from_environment() {
    let fixture = tempfile::tempdir().expect("temporary fixture");
    std::fs::write(
        fixture.path().join("App.tsx"),
        r#"
import { createContext, useContext, useState, type ReactNode } from "react";
const MESSAGES = { en: { title: "Hello" }, ko: { title: "안녕" } };
const LocaleContext = createContext({ locale: "en", t: MESSAGES.en });
function initialUiLocale() {
  const saved = localStorage.getItem("locale");
  if (saved) return saved;
  return navigator.language;
}
function useI18n() { return useContext(LocaleContext); }
export function LocaleProvider({children}: {children: ReactNode}) {
  const [locale] = useState(initialUiLocale);
  return <LocaleContext.Provider value={{locale, t: MESSAGES[locale]}}>{children}</LocaleContext.Provider>
}
export default function App() {
  const { t } = useI18n();
  return <div>{t.title}</div>
}
"#,
    )
    .expect("write fixture");
    let model =
        dui_lang_typescript::extract(fixture.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    let slot = app
        .slots
        .iter()
        .find(|slot| slot.name == "t")
        .expect("t slot");
    let serialized = serde_json::to_value(&slot.initial)
        .expect("serialize")
        .to_string();
    assert!(serialized.contains("\"fact\":\"language\""), "{serialized}");
}
