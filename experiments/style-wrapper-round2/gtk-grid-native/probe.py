#!/usr/bin/env python3
"""Read GtkGrid child placement and paint lowered fixtures."""

import hashlib
import json
import os
import sys
import traceback

DIR = os.path.dirname(os.path.abspath(__file__))
EVIDENCE = os.path.join(DIR, "evidence")
VIEWPORTS = ((390, 844), (1440, 920))


def load_json(path):
    with open(path, encoding="utf-8") as handle:
        return json.load(handle)


def write_json(path, value):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as handle:
        json.dump(value, handle, indent=2)
        handle.write("\n")


def parse_color(text):
    if not isinstance(text, str) or len(text) != 7 or text[0] != "#":
        raise ValueError(f"bad color {text}")
    return tuple(int(text[index:index + 2], 16) / 255 for index in (1, 3, 5))


def gtk_version(gtk):
    return {
        "major": gtk.get_major_version(),
        "minor": gtk.get_minor_version(),
        "micro": gtk.get_micro_version(),
        "version": f"{gtk.get_major_version()}.{gtk.get_minor_version()}.{gtk.get_micro_version()}",
    }


def import_gtk():
    import gi

    gi.require_version("Gtk", "4.0")
    gi.require_version("Gdk", "4.0")
    gi.require_version("Gsk", "4.0")
    gi.require_version("Graphene", "1.0")
    from gi.repository import Gdk, GLib, Gtk

    return Gdk, GLib, Gtk


def library_report():
    _Gdk, GLib, Gtk = import_gtk()
    report = {"gtk": gtk_version(Gtk), "import": True}
    try:
        import gi

        gi.require_version("GLib", "2.0")
        from gi.repository import GLib as GLibModule

        report["glib-2.0"] = f"{GLibModule.MAJOR_VERSION}.{GLibModule.MINOR_VERSION}.{GLibModule.MICRO_VERSION}"
    except Exception as error:
        report["glibError"] = str(error)
    try:
        import gi

        gi.require_version("Pango", "1.0")
        from gi.repository import Pango

        report["pango"] = Pango.version_string()
    except Exception as error:
        report["pangoError"] = str(error)
    return report


def apply_css(Gtk, Gdk, background):
    provider = Gtk.CssProvider()
    # Theme chrome stays out of the cell. Cell color comes from Snapshot.append_color.
    css = (
        "window, box, overlay, grid, widget {"
        f" background-color: {background}; padding: 0; margin: 0; border: none;"
        " border-radius: 0; box-shadow: none; min-width: 0; min-height: 0; }"
    )
    if hasattr(provider, "load_from_string"):
        provider.load_from_string(css)
    else:
        provider.load_from_data(css.encode())
    Gtk.StyleContext.add_provider_for_display(
        Gdk.Display.get_default(),
        provider,
        Gtk.STYLE_PROVIDER_PRIORITY_USER,
    )


def query_child(grid, widget):
    result = grid.query_child(widget)
    numbers = [item for item in result if type(item) is int] if isinstance(result, tuple) else []
    if len(numbers) < 4:
        raise RuntimeError(f"query_child returned {result!r}")
    column, row, width, height = numbers[:4]
    return {"column": column, "row": row, "width": width, "height": height}


def read_rect(rect):
    if hasattr(rect, "get_x"):
        return float(rect.get_x()), float(rect.get_y()), float(rect.get_width()), float(rect.get_height())
    origin = rect.origin
    size = rect.size
    return float(origin.x), float(origin.y), float(size.width), float(size.height)


def child_allocation(widget, root):
    result = widget.compute_bounds(root)
    if isinstance(result, tuple):
        ok, rect = result[0], result[1]
    else:
        ok, rect = True, result
    if not ok:
        raise RuntimeError(f"compute_bounds failed for {widget.get_name()}")
    x, y, width, height = read_rect(rect)
    return {
        "x": x,
        "y": y,
        "width": width,
        "height": height,
        "xi": int(round(x)),
        "yi": int(round(y)),
        "wi": int(round(width)),
        "hi": int(round(height)),
    }


_SOLID = None


def solid_widget_type():
    global _SOLID
    if _SOLID is not None:
        return _SOLID
    Gdk, _GLib, Gtk = import_gtk()
    from gi.repository import Graphene

    class Solid(Gtk.Widget):
        __gtype_name__ = "DuiGridNativeSolid"

        def __init__(self, name, width, height, color):
            super().__init__()
            rgba = Gdk.RGBA()
            if not rgba.parse(color):
                raise ValueError(color)
            self._rgba = rgba
            self._req_w = int(width)
            self._req_h = int(height)
            self.set_name(name)
            self.set_size_request(self._req_w, self._req_h)
            self.set_hexpand(False)
            self.set_vexpand(False)
            self.set_halign(Gtk.Align.FILL)
            self.set_valign(Gtk.Align.FILL)
            self.set_focusable(False)
            self.set_can_focus(False)

        def do_measure(self, orientation, _for_size):
            if orientation == Gtk.Orientation.HORIZONTAL:
                return self._req_w, self._req_w, -1, -1
            return self._req_h, self._req_h, -1, -1

        def do_snapshot(self, snapshot):
            # DrawingArea's cairo.Context needs python3-gi-cairo, which this image lacks.
            width = self.get_width()
            height = self.get_height()
            if width <= 0 or height <= 0:
                return
            rect = Graphene.Rect()
            rect.init(0, 0, float(width), float(height))
            snapshot.append_color(self._rgba, rect)

    _SOLID = Solid
    return Solid


def color_area(_Gtk, name, width, height, color):
    return solid_widget_type()(name, width, height, color)


def build_window(Gtk, fixture, width, height):
    tracks = fixture["fields"]["tracks"]
    items = fixture["fields"]["items"]
    spans = fixture["fields"]["spans"]
    placement = {child["id"]: child for child in fixture["platformFields"]["placement"]}
    row_height = int(fixture["platformFields"]["rowHeight"])
    background = fixture["platformFields"]["background"]
    grid = Gtk.Grid()
    grid.set_column_spacing(int(fixture["platformFields"].get("columnSpacing", 0)))
    grid.set_row_spacing(int(fixture["platformFields"].get("rowSpacing", 0)))
    grid.set_column_homogeneous(False)
    grid.set_row_homogeneous(False)
    grid.set_hexpand(False)
    grid.set_vexpand(False)
    grid.set_halign(Gtk.Align.START)
    grid.set_valign(Gtk.Align.START)
    widgets = []
    for item in items:
        placed = placement[item]
        if spans[item] != placed["width"]:
            raise RuntimeError(f"{item} span {spans[item]} does not match attach width {placed['width']}")
        request_width = sum(int(tracks[placed["column"] + offset]) for offset in range(placed["width"]))
        request_height = row_height * int(placed["height"])
        area = color_area(Gtk, item, request_width, request_height, placed["color"])
        grid.attach(area, int(placed["column"]), int(placed["row"]), int(placed["width"]), int(placed["height"]))
        widgets.append((item, area, placed, grid))
    overlay = Gtk.Overlay()
    backdrop = color_area(Gtk, "backdrop", width, height, background)
    backdrop.set_hexpand(True)
    backdrop.set_vexpand(True)
    overlay.set_child(backdrop)
    overlay.add_overlay(grid)
    window = Gtk.Window()
    window.set_decorated(False)
    window.set_resizable(False)
    window.set_default_size(width, height)
    window.set_child(overlay)
    return window, widgets


def snapshot_window(window, path):
    from gi.repository import Graphene, Gtk

    native = window.get_native()
    renderer = native.get_renderer()
    if renderer is None:
        raise RuntimeError("native renderer is missing")
    factor = max(1, int(window.get_scale_factor()))
    logical_w = window.get_width()
    logical_h = window.get_height()
    shot = Gtk.Snapshot()
    # Widget snapshots are logical. Scale the offscreen node so the texture is device pixels.
    if factor != 1:
        shot.scale(float(factor), float(factor))
    window.snapshot_child(window.get_child(), shot)
    node = shot.to_node()
    if node is None:
        raise RuntimeError("snapshot node is empty")
    rect = Graphene.Rect()
    rect.init(0, 0, float(logical_w * factor), float(logical_h * factor))
    texture = renderer.render_texture(node, rect)
    texture.save_to_png(path)
    digest = hashlib.sha256(open(path, "rb").read()).hexdigest()
    return {
        "width": texture.get_width(),
        "height": texture.get_height(),
        "logicalWidth": logical_w,
        "logicalHeight": logical_h,
        "scaleFactor": factor,
        "renderer": type(renderer).__name__,
        "sha256": digest,
    }


def column_widths(children):
    widths = {}
    for child in children:
        if child["query"]["width"] == 1:
            widths[child["query"]["column"]] = child["allocation"]["wi"]
    if not widths:
        raise RuntimeError("no single-column child")
    return [widths[index] for index in range(max(widths) + 1)]


def observe(window, widgets):
    children = []
    for item, widget, placed, grid in widgets:
        query = query_child(grid, widget)
        children.append({
            "id": item,
            "color": placed["color"],
            "column": query["column"],
            "row": query["row"],
            "width": query["width"],
            "height": query["height"],
            "query": query,
            "allocation": child_allocation(widget, window),
        })
    return children


def ensure_scale(scale):
    if os.environ.get("GTK_GRID_NATIVE_SCALE_APPLIED") == "1" and os.environ.get("GDK_SCALE") == str(scale):
        return
    os.environ["GDK_SCALE"] = str(scale)
    os.environ["GTK_GRID_NATIVE_SCALE_APPLIED"] = "1"
    os.execv(sys.executable, [sys.executable, *sys.argv])


def run_session(phase, scale, specs):
    Gdk, GLib, Gtk = import_gtk()
    if not Gtk.init_check():
        write_json(os.path.join(EVIDENCE, f"scale-{scale}.json"), {
            "supported": False,
            "reason": "gtk_init_check failed",
            "scaleRequested": scale,
            "backend": os.environ.get("GDK_BACKEND"),
            "display": os.environ.get("DISPLAY"),
            "gtk": gtk_version(Gtk),
        })
        raise SystemExit(2)
    state = {"index": 0, "results": [], "error": None, "gtk": gtk_version(Gtk), "css": False}

    def fail(message):
        state["error"] = message
        write_json(os.path.join(EVIDENCE, "probe-error.json"), {
            "phase": phase,
            "scale": scale,
            "error": message,
            "gtk": state["gtk"],
        })
        loop.quit()

    def capture(spec, window, widgets, ticks):
        width = window.get_width()
        height = window.get_height()
        if (width != spec["width"] or height != spec["height"]) and ticks[0] < 100:
            ticks[0] += 1
            window.set_default_size(spec["width"], spec["height"])
            return True
        try:
            os.makedirs(os.path.join(EVIDENCE, "png"), exist_ok=True)
            image = snapshot_window(window, os.path.join(EVIDENCE, spec["png"]))
            repeat = snapshot_window(window, os.path.join(EVIDENCE, spec["repeatPng"]))
            children = observe(window, widgets)
            factor = window.get_scale_factor()
            state["results"].append({
                "name": spec["name"],
                "width": spec["width"],
                "height": spec["height"],
                "obtained": {"width": width, "height": height},
                "viewportObtained": width == spec["width"] and height == spec["height"],
                "png": spec["png"],
                "repeatPng": spec["repeatPng"],
                "image": image,
                "repeat": repeat,
                "children": children,
                "scaleFactor": factor,
                "renderer": image["renderer"],
            })
        except Exception:
            fail(traceback.format_exc())
            return False
        window.destroy()
        GLib.idle_add(open_next)
        return False

    def open_next():
        if state["error"]:
            return False
        if state["index"] >= len(specs):
            loop.quit()
            return False
        spec = specs[state["index"]]
        state["index"] += 1
        if not state["css"]:
            apply_css(Gtk, Gdk, spec["background"])
            state["css"] = True
        window, widgets = build_window(Gtk, spec["fixture"], spec["width"], spec["height"])
        ticks = [0]

        def mapped(*_args):
            GLib.timeout_add(50, capture, spec, window, widgets, ticks)

        window.connect("map", mapped)
        window.present()
        return False

    loop = GLib.MainLoop()
    GLib.idle_add(open_next)
    loop.run()
    if state["error"]:
        raise SystemExit(1)
    if not state["results"]:
        fail("no window mapped")
        raise SystemExit(1)
    actual = state["results"][0]["scaleFactor"]
    display = Gdk.Display.get_default()
    mismatches = []
    for result in state["results"]:
        expected_w = result["width"] * actual
        expected_h = result["height"] * actual
        got = result["image"]
        if got["width"] != expected_w or got["height"] != expected_h:
            mismatches.append({
                "name": result["name"],
                "expected": [expected_w, expected_h],
                "texture": [got["width"], got["height"]],
            })
    if actual != scale or mismatches:
        if actual != scale:
            reason = f"widget scale factor {actual} did not match requested {scale}"
        else:
            reason = f"texture size did not match logical viewport times scale {actual}"
        write_json(os.path.join(EVIDENCE, f"scale-{scale}.json"), {
            "supported": False,
            "reason": reason,
            "scaleRequested": scale,
            "scaleFactor": actual,
            "textureMismatches": mismatches,
            "gtk": state["gtk"],
            "backend": os.environ.get("GDK_BACKEND"),
            "displayName": display.get_name() if display else None,
        })
        return None
    state["displayName"] = display.get_name() if display else None
    return state


def spec(name, fixture, width, height):
    return {
        "name": name,
        "fixture": fixture,
        "width": width,
        "height": height,
        "background": fixture["platformFields"]["background"],
        "png": f"png/{name}.png",
        "repeatPng": f"png/{name}-repeat.png",
    }


def stimulus_fixture(authored):
    return {
        "fields": {
            "tracks": authored["stimulusTracks"],
            "items": [child["id"] for child in authored["children"]],
            "spans": {child["id"]: child["width"] for child in authored["children"]},
        },
        "platformFields": {
            "placement": authored["children"],
            "rowHeight": authored["rowHeight"],
            "background": authored["background"],
            "columnSpacing": authored["columnSpacing"],
            "rowSpacing": authored["rowSpacing"],
        },
    }


def public_result(result):
    return {
        "name": result["name"],
        "width": result["width"],
        "height": result["height"],
        "obtained": result["obtained"],
        "viewportObtained": result["viewportObtained"],
        "png": result["png"],
        "repeatPng": result["repeatPng"],
        "image": result["image"],
        "repeat": result["repeat"],
        "children": result["children"],
        "scaleFactor": result["scaleFactor"],
        "renderer": result["renderer"],
    }


def main():
    phase = sys.argv[1] if len(sys.argv) > 1 else "check"
    scale = 1
    for index, arg in enumerate(sys.argv):
        if arg == "--scale" and index + 1 < len(sys.argv):
            scale = int(sys.argv[index + 1])
    os.makedirs(EVIDENCE, exist_ok=True)
    if phase == "check":
        try:
            report = library_report()
        except Exception:
            write_json(os.path.join(EVIDENCE, "library.json"), {"import": False, "error": traceback.format_exc()})
            raise SystemExit(2)
        write_json(os.path.join(EVIDENCE, "library.json"), report)
        print(json.dumps(report))
        return
    ensure_scale(scale)
    authored = load_json(os.path.join(DIR, "authored.json"))
    if phase == "extract":
        state = run_session("extract", scale, [
            spec(f"extract-{width}", stimulus_fixture(authored), width, height)
            for width, height in VIEWPORTS
        ])
        if state is None:
            print(json.dumps({"supported": False, "scale": scale}))
            return
        first = next(result for result in state["results"] if result["width"] == 390)
        widths = column_widths(first["children"])
        native = {
            "gtk": state["gtk"],
            "backend": os.environ.get("GDK_BACKEND"),
            "displayName": state["displayName"],
            "paint": "Gtk.Snapshot.append_color",
            "scaleFactor": first["scaleFactor"],
            "stimulusTracks": authored["stimulusTracks"],
            "columnWidths": widths,
            "columnWidthsByViewport": {
                str(result["width"]): column_widths(result["children"]) for result in state["results"]
            },
            "rowHeight": first["children"][0]["allocation"]["hi"],
            "rowHeights": [child["allocation"]["hi"] for child in first["children"]],
            "background": authored["background"],
            "columnSpacing": authored["columnSpacing"],
            "rowSpacing": authored["rowSpacing"],
            "children": [
                {
                    "id": child["id"],
                    "column": child["column"],
                    "row": child["row"],
                    "width": child["width"],
                    "height": child["height"],
                    "color": child["color"],
                    "allocation": child["allocation"],
                }
                for child in first["children"]
            ],
            "viewports": [public_result(result) for result in state["results"]],
        }
        write_json(os.path.join(EVIDENCE, "native-placement.json"), native)
        print(json.dumps({
            "columnWidths": native["columnWidths"],
            "byViewport": native["columnWidthsByViewport"],
            "rowHeight": native["rowHeight"],
            "query": [
                [child["id"], child["column"], child["row"], child["width"], child["height"]]
                for child in native["children"]
            ],
        }))
        return
    if phase == "realize":
        specs = []
        for name in ("target", "changed"):
            fixture = load_json(os.path.join(EVIDENCE, f"{name}-fixture.json"))
            for width, height in VIEWPORTS:
                specs.append(spec(f"s{scale}-{name}-{width}", fixture, width, height))
        state = run_session("realize", scale, specs)
        if state is None:
            print(json.dumps({"supported": False, "scale": scale}))
            return
        grouped = {}
        for result in state["results"]:
            grouped.setdefault(result["width"], {})[result["name"]] = result
        viewports = []
        hashes = {}
        for width, _height in VIEWPORTS:
            target = grouped[width][f"s{scale}-target-{width}"]
            changed = grouped[width][f"s{scale}-changed-{width}"]
            if target["image"]["sha256"] == changed["image"]["sha256"]:
                write_json(os.path.join(EVIDENCE, "probe-error.json"), {
                    "error": "identical-pixels",
                    "width": width,
                    "scale": scale,
                })
                raise SystemExit(1)
            hashes[str(width)] = {
                "target": target["image"]["sha256"],
                "changed": changed["image"]["sha256"],
                "repeat": target["repeat"]["sha256"],
            }
            viewports.append({
                "width": width,
                "height": next(height for item, height in VIEWPORTS if item == width),
                "viewportObtained": target["viewportObtained"] and changed["viewportObtained"],
                "obtained": {"target": target["obtained"], "changed": changed["obtained"]},
                "arms": {
                    "target": {
                        "png": target["png"],
                        "repeatPng": target["repeatPng"],
                        "sha256": target["image"]["sha256"],
                        "repeatSha256": target["repeat"]["sha256"],
                        "texture": {"width": target["image"]["width"], "height": target["image"]["height"]},
                        "children": target["children"],
                    },
                    "changed": {
                        "png": changed["png"],
                        "repeatPng": changed["repeatPng"],
                        "sha256": changed["image"]["sha256"],
                        "repeatSha256": changed["repeat"]["sha256"],
                        "texture": {"width": changed["image"]["width"], "height": changed["image"]["height"]},
                        "children": changed["children"],
                    },
                },
            })
        write_json(os.path.join(EVIDENCE, f"scale-{scale}.json"), {
            "supported": True,
            "scaleRequested": scale,
            "scaleFactor": state["results"][0]["scaleFactor"],
            "gtk": state["gtk"],
            "backend": os.environ.get("GDK_BACKEND"),
            "displayName": state["displayName"],
            "paint": "Gtk.Snapshot.append_color",
            "renderer": state["results"][0]["renderer"],
            "hashes": hashes,
            "viewports": viewports,
        })
        print(json.dumps({"supported": True, "scale": scale, "hashes": hashes, "gtk": state["gtk"]}))
        return
    raise SystemExit(f"unknown phase {phase}")


if __name__ == "__main__":
    main()
