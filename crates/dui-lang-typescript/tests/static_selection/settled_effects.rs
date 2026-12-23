//! Effects that settle with static data on the first visit.

use super::{slot, write};
use dui_core::source_model::Expr;
use dui_lang_typescript::extract;
use std::path::Path;

#[test]
fn direct_json_fetch_initializes_a_component_prop() {
    let project = tempfile::tempdir().expect("fixture");
    write(
        &project.path().join("public/settings.json"),
        r#"{"title":"Settings","count":2}"#,
    );
    write(&project.path().join("index.html"), "<!doctype html>");
    write(
        &project.path().join("Viewer.tsx"),
        r#"
async function json(url: string) {
  const response = await fetch(url);
  return response.json();
}
function Viewer({ settings }: { settings?: { title: string; count: number } }) {
  return <h1>{settings.title}</h1>;
}
const settings = await json("/settings.json");
document.getElementById("root").render(<Viewer settings={settings} />);
"#,
    );
    let model = extract(project.path(), Path::new("Viewer.tsx")).expect("extract");
    let settings = slot(&model, "Viewer", "settings");
    assert_eq!(
        settings.initial,
        Some(Expr::Literal {
            value: serde_json::json!({"title":"Settings","count":2})
        })
    );
}

#[test]
fn settled_static_json_effect_uses_a_bounded_pure_transform() {
    let project = tempfile::tempdir().expect("fixture");
    write(
        &project.path().join("archive/report.json"),
        r#"{"total":2,"items":[{"name":"first"}]}"#,
    );
    write(
        &project.path().join("index.html"),
        r#"<!doctype html><meta name="dui-static-archive" content="./archive">"#,
    );
    write(
        &project.path().join("Card.tsx"),
        r#"
import { useEffect, useState } from "react";
function archiveBase(): string | null {
  if (typeof document === "undefined") return null;
  const meta = document.querySelector('meta[name="dui-static-archive"]');
  const value = meta?.content?.trim();
  return value ? value.replace(/\/+$/, "") : null;
}
function reportUrl(): string {
  const base = archiveBase();
  return base ? `${base}/report.json` : "/report.json";
}
function decodeReport(raw: any) {
  return { total: raw.total, first: raw.items[0].name };
}
export function Card() {
  const [report, setReport] = useState<any>(null);
  useEffect(() => {
    const controller = new AbortController();
    fetch(reportUrl(), { cache: "no-store", signal: controller.signal })
      .then((res) => (res.ok ? res.json() : null))
      .then((raw) => {
        if (!controller.signal.aborted) setReport(decodeReport(raw));
      })
      .catch(() => {
        if (!controller.signal.aborted) setReport(null);
      });
    return () => controller.abort();
  }, []);
  return <p>{report?.first}</p>;
}
"#,
    );
    let model = extract(project.path(), Path::new("Card.tsx")).expect("extract");
    let report = slot(&model, "Card", "report");
    let first_visit = report
        .first_visit
        .as_ref()
        .expect("settled report first visit");
    let json = serde_json::to_value(first_visit).expect("json");
    assert!(
        json.to_string().contains("decodeReport") || json.to_string().contains("total"),
        "first visit must carry the bounded transform expression: {json}"
    );
    assert!(
        !json.to_string().contains("\"kind\":\"opaque\""),
        "settled transform must not stay opaque: {json}"
    );
}

#[test]
fn row_keyed_static_json_effect_uses_the_singleton_first_visit_row() {
    let project = tempfile::tempdir().expect("fixture");
    write(
        &project.path().join("public/data/one.json"),
        r#"{"total":7}"#,
    );
    write(&project.path().join("index.html"), "<!doctype html>");
    write(
        &project.path().join("App.tsx"),
        r#"
import { useEffect, useState } from "react";
function dataUrl(key: string): string {
  return `/data/${encodeURIComponent(key)}.json`;
}
function decode(raw: any) {
  return { total: raw.total };
}
function Child({ row }: { row: { key: string } }) {
  const [report, setReport] = useState<any>(null);
  useEffect(() => {
    const controller = new AbortController();
    fetch(dataUrl(row.key), { cache: "no-store", signal: controller.signal })
      .then((res) => (res.ok ? res.json() : null))
      .then((raw) => {
        if (!controller.signal.aborted) setReport(decode(raw));
      });
    return () => controller.abort();
  }, [row.key]);
  return <span>{report?.total}</span>;
}
export function App() {
  return <Child row={{ key: "one" }} />;
}
"#,
    );
    let model = extract(project.path(), Path::new("App.tsx")).expect("extract");
    let report = slot(&model, "Child", "report");
    let json =
        serde_json::to_value(report.first_visit.as_ref().expect("first visit")).expect("json");
    assert!(
        json.to_string().contains("staticAsset") || json.to_string().contains("total"),
        "row-keyed JSON must be linked: {json}"
    );
}

#[test]
fn static_document_meta_can_prove_a_memoized_render_url_factory() {
    let project = tempfile::tempdir().expect("fixture");
    write(
        &project.path().join("index.html"),
        r#"<!doctype html><meta name="dui-static-archive" content="./archive">"#,
    );
    write(
        &project.path().join("Card.tsx"),
        r#"
function archiveBase(): string | null {
  if (typeof document === "undefined") return null;
  const meta = document.querySelector('meta[name="dui-static-archive"]');
  const value = meta?.content?.trim();
  return value ? value.replace(/\/+$/, "") : null;
}
function fileUrl(name: string, key: string): string {
  const base = archiveBase();
  return base
    ? `${base}/${encodeURIComponent(key)}/${encodeURIComponent(name)}`
    : `/archive/${encodeURIComponent(name)}?run=${encodeURIComponent(key)}`;
}
const urls = new WeakMap<object, (name: string) => string>();
function urlFor(row: { key: string }) {
  let url = urls.get(row);
  if (!url) {
    url = (name: string) => fileUrl(name, row.key);
    urls.set(row, url);
  }
  return url;
}
export function Card({ row }: { row: { key: string } }) {
  const imageUrl = urlFor(row);
  return <img src={imageUrl("capture.png")} />;
}
"#,
    );
    let model = extract(project.path(), Path::new("Card.tsx")).expect("extract");
    let image_url = slot(&model, "Card", "imageUrl");
    let json =
        serde_json::to_value(image_url.initial.as_ref().expect("image url factory")).expect("json");
    assert!(
        !json.to_string().contains("\"kind\":\"opaque\""),
        "memoized static URL factory must not stay opaque: {json}"
    );
}
