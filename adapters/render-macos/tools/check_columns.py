#!/usr/bin/env python3
"""Validate the macOS render columns against the shared inventory and column contract."""

import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rendercells

ROOT = Path(__file__).resolve().parents[3]
ALLOWED_REASONS = {"not-implemented", "partial", "platform-lacks", "no-official-renderer-proof", "assertion-failed", "placeholder-only"}


def check_column(path: Path, renderer: str, errors: list[str]) -> None:
    try:
        column = json.loads(path.read_text())
    except Exception as error:
        errors.append(f"{path}: unreadable JSON: {error}")
        return
    if column.get("schemaVersion") != 1:
        errors.append(f"{path}: schemaVersion is not 1")
    if column.get("platform") != f"macos-{renderer}":
        errors.append(f"{path}: wrong platform {column.get('platform')}")
    renderer_info = column.get("renderer")
    if not isinstance(renderer_info, dict) or not all(renderer_info.get(key) for key in ("name", "version", "environment")):
        errors.append(f"{path}: incomplete renderer identity")
    if not isinstance(column.get("sourceModelCommit"), str) or len(column["sourceModelCommit"]) != 40:
        errors.append(f"{path}: invalid sourceModelCommit")
    rows = column.get("cells")
    if not isinstance(rows, list):
        errors.append(f"{path}: cells is not a list")
        return
    actual = [row.get("cell") if isinstance(row, dict) else None for row in rows]
    if actual != rendercells.CELLS:
        errors.append(f"{path}: cell list/order differs from the shared 1,382-cell inventory")
    if len(set(actual)) != len(actual):
        errors.append(f"{path}: duplicate cells")
    for row in rows:
        if not isinstance(row, dict):
            continue
        cell = row.get("cell")
        status = row.get("status")
        if status == "supported":
            for key in ("mapping", "fixture", "check"):
                if not row.get(key):
                    errors.append(f"{path}: {cell} supported row lacks {key}")
            if "reason" in row:
                errors.append(f"{path}: {cell} supported row has a reason")
            fixture = row.get("fixture")
            if fixture and not (ROOT / fixture).exists():
                errors.append(f"{path}: {cell} fixture is missing: {fixture}")
            expected_command = f"python3 adapters/render-macos/tools/check_cells.py --renderer {renderer} --cell '{cell}'"
            if row.get("check") != expected_command:
                errors.append(f"{path}: {cell} has a wrong check command")
        elif status == "unsupported":
            if row.get("reason") not in ALLOWED_REASONS:
                errors.append(f"{path}: {cell} unsupported row lacks a valid reason")
        else:
            errors.append(f"{path}: {cell} has invalid status {status}")


def main() -> int:
    errors: list[str] = []
    for renderer in ("swiftui", "appkit"):
        check_column(ROOT / "rules/render" / f"macos-{renderer}.json", renderer, errors)
    if errors:
        for error in errors[:80]:
            print(error, file=sys.stderr)
        print(f"column check failed: {len(errors)} errors", file=sys.stderr)
        return 1
    print(json.dumps({"ok": True, "columns": 2, "cellsPerColumn": len(rendercells.CELLS)}))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
