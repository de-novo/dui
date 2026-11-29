#!/usr/bin/env python3
"""Copy an existing invalidation runner and record renderer invocations.

The copy reads window.__duiRendererInvocations. It does not add a canvas.
The paired runner's card id walks up to the mounted node id so desktop and
mobile use the same screen instance the renderer receives.
"""

from pathlib import Path
import sys

RENDER_OLD = "renders: [...(window.__duiRendered ?? [])]"
RENDER_NEW = (
    "renders: [...(window.__duiRendered ?? [])], "
    "rendererInvocations: [...(window.__duiRendererInvocations ?? [])]"
)
RESET_OLD = "window.__duiRendered = [];"
RESET_NEW = "window.__duiRendered = [];\n    window.__duiRendererInvocations = [];"
SAMPLE_OLD = "renders: result.renders ?? [],"
SAMPLE_NEW = "renders: result.renders ?? [],\n          rendererInvocations: result.rendererInvocations ?? [],"
PAIRED_ID_OLD = (
    'id: card?.getAttribute("data-id") ?? card?.dataset.screenId ?? card?.getAttribute("title") ?? "",'
)
PAIRED_ID_NEW = """id: card?.closest("[data-id]")?.getAttribute("data-id") ?? card?.getAttribute("data-id") ?? card?.dataset.screenId ?? card?.getAttribute("title") ?? "","""


def replace_count(text: str, old: str, new: str, expected: int, label: str) -> str:
    count = text.count(old)
    if count != expected:
        raise SystemExit(f"{label}: expected {expected} matches, found {count}")
    return text.replace(old, new)


def main() -> None:
    source = Path(sys.argv[1])
    dest = Path(sys.argv[2])
    kind = sys.argv[3]
    if kind not in {"workloads", "paired"}:
        raise SystemExit(f"unknown runner kind {kind}")
    text = source.read_text()
    reset_expected = 1
    render_expected = 2
    text = replace_count(text, RESET_OLD, RESET_NEW, reset_expected, f"{source} reset")
    text = replace_count(text, RENDER_OLD, RENDER_NEW, render_expected, f"{source} render copy")
    text = replace_count(text, SAMPLE_OLD, SAMPLE_NEW, 1, f"{source} sample field")
    if kind == "paired":
        text = replace_count(text, PAIRED_ID_OLD, PAIRED_ID_NEW, 1, f"{source} card id")
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_text(text)
    print(dest)


if __name__ == "__main__":
    main()
