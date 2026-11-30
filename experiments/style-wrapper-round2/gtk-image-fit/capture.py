#!/usr/bin/env python3
"""Capture authored GtkPicture widgets or independently realize lowered image.fit plans.

Opt-in GTK 4.24.1 experiment. Reads live GtkPicture content-fit, allocation,
actual GdkPaintable intrinsic dimensions, and stable content-bound asset identity.
Pure extraction/realization helpers are importable without GTK.
"""

import gzip
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time
import xml.etree.ElementTree as ET

HERE = Path(__file__).resolve().parent
VIEWPORTS = ((390, 844), (1440, 920))
PINNED_GTK_VERSION = "4.24.1"
VALID_FITS = ("fill", "contain", "cover", "scale-down")
ASSET_ID_RE = re.compile(r"^([a-z0-9-]+)#([0-9a-f]{16})$")

EXTRACT_MODES = (
    "source",
    "small-source",
)
REALIZE_MODES = (
    "target",
    "repeat",
    "fit-cover",
    "fit-fill",
    "fit-scale-down",
    "asset-swapped",
    "small-target",
    "small-contain",
    "small-cover",
    "small-fill",
)
PLAN_KEY_BY_MODE = {
    "target": "target",
    "repeat": "repeat",
    "fit-cover": "fitCover",
    "fit-fill": "fitFill",
    "fit-scale-down": "fitScaleDown",
    "asset-swapped": "assetSwapped",
    "small-target": "smallTarget",
    "small-contain": "smallContain",
    "small-cover": "smallCover",
    "small-fill": "smallFill",
}


def load_authored(path=None):
    target = Path(path) if path is not None else HERE / "authored.json"
    data = json.loads(target.read_text(encoding="utf-8"))
    if data.get("meaning") != "image.fit":
        raise ValueError(f"invalid authored meaning: {data.get('meaning')!r}")
    if data.get("sourceOperation") != "Gtk.Picture.content-fit":
        raise ValueError(f"invalid sourceOperation: {data.get('sourceOperation')!r}")
    if data.get("targetOperation") != "paint-picture":
        raise ValueError(f"invalid targetOperation: {data.get('targetOperation')!r}")
    box = (data.get("presentation") or {}).get("box") or {}
    if int(box.get("width", 0)) <= 0 or int(box.get("height", 0)) <= 0:
        raise ValueError("presentation.box width/height must be positive")
    for key in ("primary", "small"):
        spec = data.get(key) or {}
        if spec.get("fit") not in VALID_FITS:
            raise ValueError(f"authored.{key}.fit unsupported: {spec.get('fit')!r}")
        if not isinstance(spec.get("asset"), str) or not ASSET_ID_RE.match(spec["asset"]):
            raise ValueError(f"authored.{key}.asset invalid: {spec.get('asset')!r}")
        size = spec.get("intrinsicSize") or {}
        if int(size.get("width", 0)) <= 0 or int(size.get("height", 0)) <= 0:
            raise ValueError(f"authored.{key}.intrinsicSize must be positive")
    return data


def parse_source_ui(path=None):
    target = Path(path) if path is not None else HERE / "source.ui"
    root = ET.fromstring(target.read_text(encoding="utf-8"))
    if root.tag != "interface":
        raise ValueError(f"expected <interface> root, got <{root.tag}>")
    objects = {}

    def walk(elem):
        for obj in elem.findall("object"):
            obj_id = obj.attrib.get("id")
            obj_class = obj.attrib.get("class")
            if obj_id and obj_class:
                props = {
                    prop.attrib["name"]: (prop.text or "")
                    for prop in obj.findall("property")
                    if prop.find("object") is None
                }
                objects[obj_id] = {"class": obj_class, "properties": props}
            for prop in obj.findall("property"):
                walk(prop)
            for child in obj.findall("child"):
                walk(child)

    walk(root)
    return objects


def build_css(authored):
    pres = authored["presentation"]
    bg = pres["background"]
    letterbox_bg = pres["letterboxBackground"]
    pad = int(pres["stagePadding"])
    return " ".join([
        "window, box, overlay {"
        f" background-color: {bg};"
        " padding: 0; margin: 0; border: none; border-radius: 0;"
        " box-shadow: none; outline: none; min-width: 0; min-height: 0; }",
        f"#stage {{ padding: {pad}px; }}",
        f"#picture-backdrop {{ background-color: {letterbox_bg}; }}",
        "picture {"
        " background-color: transparent;"
        " padding: 0; margin: 0; border: none; border-radius: 0;"
        " box-shadow: none; outline: none; min-width: 0; min-height: 0; }",
    ])


def content_fit_to_name(value, fit_map):
    for name, candidate in fit_map.items():
        if value == candidate:
            return name
    nick = getattr(value, "value_nick", None)
    if nick in fit_map:
        return nick
    raise ValueError(f"unsupported Gtk.ContentFit: {value!r}")


def name_to_content_fit(name, fit_map):
    if name not in fit_map:
        raise ValueError(f"unsupported GTK content-fit name: {name!r}")
    return fit_map[name]


def stable_asset_identity(file_path):
    path = Path(file_path)
    if not path.is_file():
        raise FileNotFoundError(f"asset file not found: {file_path}")
    data = path.read_bytes()
    digest = hashlib.sha256(data).hexdigest()
    key = path.stem
    if not re.match(r"^[a-z0-9-]+$", key):
        raise ValueError(f"invalid asset stem: {key!r}")
    return {
        "assetId": f"{key}#{digest[:16]}",
        "assetKey": key,
        "basename": path.name,
        "sha256": digest,
        "bytes": len(data),
    }


def resolve_asset_from_id(asset_id, assets_dir):
    if not isinstance(asset_id, str):
        raise ValueError(f"asset id must be a string, got {asset_id!r}")
    match = ASSET_ID_RE.match(asset_id)
    if not match:
        raise ValueError(f"invalid stable asset id: {asset_id!r}")
    key, expected_prefix = match.group(1), match.group(2)
    candidate = Path(assets_dir) / f"{key}.png"
    info = stable_asset_identity(candidate)
    if info["sha256"][:16] != expected_prefix:
        raise ValueError(
            f"asset sha256 prefix mismatch for {key}: expected {expected_prefix}, got {info['sha256'][:16]}"
        )
    return {**info, "path": str(candidate)}


def _clean_float(value):
    num = round(float(value), 6)
    if num.is_integer():
        return int(num)
    return num


def extract_from_picture(picture, fit_map):
    """Extract asset, fit, intrinsicSize, and live GtkPicture/GdkPaintable state."""
    fit_name = content_fit_to_name(picture.get_content_fit(), fit_map)
    can_shrink = bool(picture.get_can_shrink())

    gfile = picture.get_file()
    if gfile is None:
        raise RuntimeError("GtkPicture has no backing GFile for stable asset identity")
    file_path = gfile.get_path()
    if not file_path:
        raise RuntimeError("GtkPicture GFile has no local path")
    asset_info = stable_asset_identity(file_path)

    paintable = picture.get_paintable()
    if paintable is None:
        raise RuntimeError("GtkPicture has no live GdkPaintable")
    intrinsic_w = int(paintable.get_intrinsic_width())
    intrinsic_h = int(paintable.get_intrinsic_height())
    if intrinsic_w <= 0 or intrinsic_h <= 0:
        raise RuntimeError(
            f"GdkPaintable intrinsic dimensions unresolved: {intrinsic_w}x{intrinsic_h}"
        )
    intrinsic_aspect = _clean_float(paintable.get_intrinsic_aspect_ratio())
    paintable_flags = int(paintable.get_flags()) if hasattr(paintable, "get_flags") else None
    texture_w = int(paintable.get_width()) if hasattr(paintable, "get_width") else None
    texture_h = int(paintable.get_height()) if hasattr(paintable, "get_height") else None

    values = {
        "asset": asset_info["assetId"],
        "fit": fit_name,
        "intrinsicSize": {
            "width": intrinsic_w,
            "height": intrinsic_h,
        },
    }
    return {
        "operation": "Gtk.Picture.content-fit",
        "values": values,
        "pictureState": {
            "contentFit": fit_name,
            "canShrink": can_shrink,
            "assetId": asset_info["assetId"],
            "assetKey": asset_info["assetKey"],
            "assetBasename": asset_info["basename"],
            "assetSha256": asset_info["sha256"],
            "assetBytes": asset_info["bytes"],
            "paintable": {
                "type": type(paintable).__name__,
                "intrinsicWidth": intrinsic_w,
                "intrinsicHeight": intrinsic_h,
                "intrinsicAspectRatio": intrinsic_aspect,
                "textureWidth": texture_w,
                "textureHeight": texture_h,
                "flags": paintable_flags,
            },
        },
    }


def realize_into_picture(picture, plan, fit_map, assets_dir, file_factory, can_shrink=True):
    """Configure a fresh GtkPicture solely from a lowered paint-picture plan."""
    if plan.get("operation") != "paint-picture":
        raise ValueError(f"expected paint-picture operation, got {plan.get('operation')!r}")
    fields = plan.get("fields") or {}
    asset_id = fields.get("asset")
    fit_name = fields.get("fit")
    intrinsic = fields.get("intrinsicSize") or {}
    expected_w = intrinsic.get("width")
    expected_h = intrinsic.get("height")
    if not isinstance(expected_w, int) or expected_w <= 0 or not isinstance(expected_h, int) or expected_h <= 0:
        raise ValueError(f"lowered plan intrinsicSize must have positive int width/height, got {intrinsic!r}")

    resolved = resolve_asset_from_id(asset_id, assets_dir)
    fit_enum = name_to_content_fit(fit_name, fit_map)

    picture.set_can_shrink(bool(can_shrink))
    picture.set_content_fit(fit_enum)
    picture.set_file(file_factory(resolved["path"]))

    paintable = picture.get_paintable()
    if paintable is None:
        raise RuntimeError(f"realized GtkPicture failed to load paintable from {resolved['basename']}")
    actual_w = int(paintable.get_intrinsic_width())
    actual_h = int(paintable.get_intrinsic_height())
    if actual_w != expected_w or actual_h != expected_h:
        raise ValueError(
            f"realized paintable intrinsicSize {actual_w}x{actual_h} != planned {expected_w}x{expected_h}"
        )

    return {
        "appliedFields": {
            "asset": asset_id,
            "fit": fit_name,
            "intrinsicSize": {"width": expected_w, "height": expected_h},
        },
        "asset": {
            "assetId": resolved["assetId"],
            "assetKey": resolved["assetKey"],
            "basename": resolved["basename"],
            "sha256": resolved["sha256"],
            "bytes": resolved["bytes"],
        },
    }


def read_widget_measure(widget, horizontal_value, vertical_value):
    h_res = tuple(widget.measure(horizontal_value, -1))
    v_res = tuple(widget.measure(vertical_value, -1))
    return {
        "horizontal": {"min": int(h_res[0]), "nat": int(h_res[1])},
        "vertical": {"min": int(v_res[0]), "nat": int(v_res[1])},
    }


def linked_runtime():
    rows = []
    seen = set()
    interesting = (
        "libgtk-4",
        "libglib-2.0",
        "libgobject-2.0",
        "libgio-2.0",
        "libgdk_pixbuf",
        "libpng",
        "libcairo.so",
        "libpixman",
    )
    try:
        lines = Path("/proc/self/maps").read_text(encoding="utf-8", errors="replace").splitlines()
    except OSError as error:
        return {"error": str(error), "maps": []}
    for line in lines:
        parts = line.split()
        if len(parts) < 6:
            continue
        path = parts[-1]
        if not path.startswith("/") or path in seen:
            continue
        if not any(token in path for token in interesting):
            continue
        seen.add(path)
        try:
            data = Path(path).read_bytes()
            stat = os.stat(path)
        except OSError as error:
            rows.append({"path": path, "error": str(error)})
            continue
        rows.append({
            "path": path,
            "sha256": hashlib.sha256(data).hexdigest(),
            "size": stat.st_size,
        })
    marker = None
    marker_path = Path("/etc/gtk-pinned-runtime")
    if marker_path.is_file():
        marker = marker_path.read_text(encoding="utf-8")
    return {"maps": rows, "runtimeMarker": marker}


def _read_bounds(widget, window):
    result = widget.compute_bounds(window)
    if isinstance(result, tuple):
        ok, rect = result[0], result[1]
    else:
        ok, rect = True, result
    if not ok:
        return None
    if hasattr(rect, "get_x"):
        return [float(rect.get_x()), float(rect.get_y()), float(rect.get_width()), float(rect.get_height())]
    return [float(rect.origin.x), float(rect.origin.y), float(rect.size.width), float(rect.size.height)]


def _wait_for_stable_picture(
    GLib,
    Gtk,
    window,
    frame,
    picture,
    width,
    height,
    expected_box,
    min_elapsed_s=0.14,
    timeout_s=4.0,
):
    ctx = GLib.MainContext.default()
    start = time.monotonic()
    deadline = start + timeout_s
    last = None
    stable_ticks = 0
    while time.monotonic() < deadline:
        while ctx.pending():
            ctx.iteration(False)
        frame_bounds = _read_bounds(frame, window)
        picture_bounds = _read_bounds(picture, window)
        picture_measure = read_widget_measure(picture, Gtk.Orientation.HORIZONTAL, Gtk.Orientation.VERTICAL)
        frame_measure = read_widget_measure(frame, Gtk.Orientation.HORIZONTAL, Gtk.Orientation.VERTICAL)
        paintable = picture.get_paintable()
        stage = window.get_child()
        ready = (
            window.get_width() == width
            and window.get_height() == height
            and stage is not None
            and stage.get_width() > 0
            and stage.get_height() > 0
            and paintable is not None
            and paintable.get_intrinsic_width() > 0
            and paintable.get_intrinsic_height() > 0
            and frame_bounds == expected_box
            and picture_bounds == expected_box
        )
        if ready:
            snapshot = (
                tuple(frame_bounds),
                tuple(picture_bounds),
                picture_measure["horizontal"]["min"],
                picture_measure["horizontal"]["nat"],
                picture_measure["vertical"]["min"],
                picture_measure["vertical"]["nat"],
                int(paintable.get_intrinsic_width()),
                int(paintable.get_intrinsic_height()),
            )
            if snapshot == last:
                stable_ticks += 1
                if stable_ticks >= 4 and (time.monotonic() - start) >= min_elapsed_s:
                    return frame_bounds, picture_bounds, frame_measure, picture_measure
            else:
                last = snapshot
                stable_ticks = 0
        time.sleep(0.025)
    raise RuntimeError(f"picture layout failed to stabilize before timeout (last={last}, frame={frame_bounds}, pic={picture_bounds})")


def _new_stage_box(Gtk):
    stage = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
    stage.set_name("stage")
    stage.set_halign(Gtk.Align.FILL)
    stage.set_valign(Gtk.Align.FILL)
    stage.set_hexpand(True)
    stage.set_vexpand(True)
    return stage


def _new_independent_frame_and_picture(Gtk, name, box_width, box_height):
    frame = Gtk.Overlay()
    frame.set_name(f"frame-{name}")
    frame.set_halign(Gtk.Align.START)
    frame.set_valign(Gtk.Align.START)
    frame.set_hexpand(False)
    frame.set_vexpand(False)
    frame.set_overflow(Gtk.Overflow.VISIBLE)

    backdrop = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
    backdrop.set_name("picture-backdrop")
    backdrop.set_size_request(int(box_width), int(box_height))
    backdrop.set_halign(Gtk.Align.FILL)
    backdrop.set_valign(Gtk.Align.FILL)
    backdrop.set_hexpand(False)
    backdrop.set_vexpand(False)
    frame.set_child(backdrop)

    picture = Gtk.Picture()
    picture.set_name(f"realized-{name}")
    picture.set_halign(Gtk.Align.FILL)
    picture.set_valign(Gtk.Align.FILL)
    picture.set_hexpand(False)
    picture.set_vexpand(False)
    picture.set_can_focus(False)
    picture.set_focusable(False)
    frame.add_overlay(picture)
    frame.set_measure_overlay(picture, False)
    frame.set_clip_overlay(picture, False)
    return frame, picture


def run_capture(phase, out_dir, authored_path=None):
    if phase not in ("extract", "realize"):
        raise ValueError(f"phase must be 'extract' or 'realize', got {phase!r}")
    sys.path.insert(0, str(HERE.parent / "gtk-grid-native"))
    from probe import gtk_version, import_gtk, snapshot_window

    Gdk, GLib, Gtk = import_gtk()
    from gi.repository import GdkX11, Gio

    Gtk.init()
    version = gtk_version(Gtk)["version"]
    assert version == PINNED_GTK_VERSION, f"expected GTK {PINNED_GTK_VERSION}, got {version}"

    fit_map = {
        "fill": Gtk.ContentFit.FILL,
        "contain": Gtk.ContentFit.CONTAIN,
        "cover": Gtk.ContentFit.COVER,
        "scale-down": Gtk.ContentFit.SCALE_DOWN,
    }

    authored = load_authored(authored_path)
    pres = authored["presentation"]
    pad = float(pres["stagePadding"])
    box_w = float(pres["box"]["width"])
    box_h = float(pres["box"]["height"])
    expected_box = [pad, pad, box_w, box_h]
    can_shrink = bool(pres["canShrink"])
    assets_dir = HERE / "assets"

    css = Gtk.CssProvider()
    css_text = build_css(authored)
    if hasattr(css, "load_from_string"):
        css.load_from_string(css_text)
    else:
        css.load_from_data(css_text.encode("utf-8"))
    Gtk.StyleContext.add_provider_for_display(
        Gdk.Display.get_default(),
        css,
        Gtk.STYLE_PROVIDER_PRIORITY_USER,
    )

    out = Path(out_dir)
    out.mkdir(parents=True, exist_ok=True)
    scale = int(os.environ["GDK_SCALE"])
    linked = linked_runtime()
    modes = EXTRACT_MODES if phase == "extract" else REALIZE_MODES

    extract_ids = {
        "source": (authored["primaryFrameId"], authored["primaryPictureId"], "read.json"),
        "small-source": (authored["smallFrameId"], authored["smallPictureId"], "read-small.json"),
    }

    for width, height in VIEWPORTS:
        case = out / f"{width}-{scale}"
        case.mkdir(parents=True, exist_ok=True)
        for mode in modes:
            if phase == "extract":
                frame_id, picture_id, read_name = extract_ids[mode]
                builder = Gtk.Builder.new_from_file(str(HERE / "source.ui"))
                frame = builder.get_object(frame_id)
                picture = builder.get_object(picture_id)
                assert frame is not None, f"missing authored frame {frame_id}"
                assert picture is not None, f"missing authored picture {picture_id}"
            else:
                lowered = json.loads((case / "lowered.json").read_text(encoding="utf-8"))
                plan = lowered[PLAN_KEY_BY_MODE[mode]]
                frame, picture = _new_independent_frame_and_picture(Gtk, mode, box_w, box_h)
                realize_into_picture(
                    picture,
                    plan,
                    fit_map,
                    assets_dir,
                    Gio.File.new_for_path,
                    can_shrink=can_shrink,
                )

            stage = _new_stage_box(Gtk)
            stage.append(frame)
            window = Gtk.Window(decorated=False, resizable=False)
            window.set_default_size(width, height)
            window.set_child(stage)
            window.present()

            frame_bounds, picture_bounds, frame_measure, picture_measure = _wait_for_stable_picture(
                GLib,
                Gtk,
                window,
                frame,
                picture,
                width,
                height,
                expected_box=expected_box,
                min_elapsed_s=0.14,
            )

            assert window.get_scale_factor() == scale

            extracted = extract_from_picture(picture, fit_map)
            if phase == "extract":
                _, _, read_name = extract_ids[mode]
                (case / read_name).write_text(
                    json.dumps(
                        {"operation": extracted["operation"], "values": extracted["values"]},
                        indent=2,
                        ensure_ascii=False,
                    )
                    + "\n",
                    encoding="utf-8",
                )

            window.get_display().sync()
            xid = GdkX11.X11Surface.get_xid(window.get_surface())
            xwd = subprocess.check_output(["xwd", "-silent", "-nobdrs", "-screen", "-id", hex(xid)])
            (case / f"{mode}.xwd.gz").write_bytes(gzip.compress(xwd, mtime=0))
            snap = snapshot_window(window, str(case / f"{mode}.png"))
            assert [snap["width"], snap["height"]] == [width * scale, height * scale]

            record = {
                "gtk": version,
                "backend": os.environ.get("GDK_BACKEND"),
                "mode": mode,
                "viewport": [width, height],
                "scale": scale,
                "extractedValues": extracted["values"],
                "pictureState": extracted["pictureState"],
                "frameMeasure": frame_measure,
                "pictureMeasure": picture_measure,
                "frameBounds": frame_bounds,
                "pictureBounds": picture_bounds,
                "linked": linked,
                "capture": snap,
                "x11": {"xid": hex(xid), "xwdSha256": hashlib.sha256(xwd).hexdigest()},
            }
            (case / f"{mode}.json").write_text(
                json.dumps(record, indent=2, ensure_ascii=False) + "\n",
                encoding="utf-8",
            )
            window.destroy()


def main():
    args = sys.argv[1:]
    authored_path = None
    if "--authored" in args:
        idx = args.index("--authored")
        if idx + 1 >= len(args):
            raise SystemExit("missing value for --authored")
        authored_path = args[idx + 1]
        del args[idx : idx + 2]
    if len(args) != 2:
        raise SystemExit("usage: capture.py [--authored <path>] <extract|realize> <out-dir>")
    run_capture(args[0], args[1], authored_path=authored_path)


if __name__ == "__main__":
    main()
