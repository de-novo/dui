from pathlib import Path
import unittest

import capture

HERE = Path(__file__).resolve().parent
FIT_MAP = {
    "fill": "FILL",
    "contain": "CONTAIN",
    "cover": "COVER",
    "scale-down": "SCALE_DOWN",
}


class FakeGFile:
    def __init__(self, path):
        self._path = str(path)

    def get_path(self):
        return self._path


class FakePaintable:
    def __init__(self, width, height, flags=3):
        self._w = width
        self._h = height
        self._flags = flags

    def get_intrinsic_width(self):
        return self._w

    def get_intrinsic_height(self):
        return self._h

    def get_intrinsic_aspect_ratio(self):
        return (self._w / self._h) if self._h else 0.0

    def get_width(self):
        return self._w

    def get_height(self):
        return self._h

    def get_flags(self):
        return self._flags


class FakePicture:
    def __init__(self, fit="CONTAIN", can_shrink=True, gfile=None, paintable=None, dims_by_stem=None):
        self._fit = fit
        self._can_shrink = can_shrink
        self._gfile = gfile
        self._paintable = paintable
        self._dims_by_stem = dims_by_stem or {
            "wide-large": (384, 192),
            "wide-alt": (384, 192),
            "small-portrait": (64, 96),
        }

    def get_content_fit(self):
        return self._fit

    def set_content_fit(self, fit):
        self._fit = fit

    def get_can_shrink(self):
        return self._can_shrink

    def set_can_shrink(self, value):
        self._can_shrink = bool(value)

    def get_file(self):
        return self._gfile

    def set_file(self, gfile):
        self._gfile = gfile
        stem = Path(gfile.get_path()).stem
        if stem in self._dims_by_stem:
            w, h = self._dims_by_stem[stem]
            self._paintable = FakePaintable(w, h)
        else:
            self._paintable = None

    def get_paintable(self):
        return self._paintable


class CaptureHelperTests(unittest.TestCase):
    def test_authored_and_source_ui_align(self):
        authored = capture.load_authored()
        objects = capture.parse_source_ui()
        self.assertIn("frame-primary", objects)
        self.assertIn("picture-primary", objects)
        self.assertIn("frame-small", objects)
        self.assertIn("picture-small", objects)
        self.assertEqual(objects["picture-primary"]["class"], "GtkPicture")
        self.assertEqual(objects["picture-primary"]["properties"]["content-fit"], "contain")
        self.assertEqual(objects["picture-primary"]["properties"]["file"], "assets/wide-large.png")
        self.assertEqual(objects["picture-primary"]["properties"]["can-shrink"], "true")
        self.assertEqual(objects["picture-small"]["properties"]["content-fit"], "scale-down")
        self.assertEqual(objects["picture-small"]["properties"]["file"], "assets/small-portrait.png")
        css = capture.build_css(authored)
        self.assertIn("#picture-backdrop { background-color: #d4cbb8; }", css)
        self.assertIn("#stage { padding: 16px; }", css)

    def test_stable_asset_identity_and_resolution(self):
        authored = capture.load_authored()
        for key, spec in authored["assets"].items():
            info = capture.stable_asset_identity(HERE / spec["file"])
            self.assertEqual(info["assetId"], spec["assetId"])
            self.assertEqual(info["sha256"], spec["sha256"])
            resolved = capture.resolve_asset_from_id(spec["assetId"], HERE / "assets")
            self.assertEqual(resolved["assetKey"], key)
            self.assertTrue(Path(resolved["path"]).is_file())

        with self.assertRaises(ValueError):
            capture.resolve_asset_from_id("wide-large#0000000000000000", HERE / "assets")
        with self.assertRaises(ValueError):
            capture.resolve_asset_from_id("../wide-large#8986738e319a9070", HERE / "assets")

    def test_extract_from_picture_reads_live_state_and_rejects_unresolved_intrinsic(self):
        authored = capture.load_authored()
        pic = FakePicture(
            fit="CONTAIN",
            can_shrink=True,
            gfile=FakeGFile(HERE / "assets" / "wide-large.png"),
            paintable=FakePaintable(384, 192),
        )
        out = capture.extract_from_picture(pic, FIT_MAP)
        self.assertEqual(out["operation"], "Gtk.Picture.content-fit")
        self.assertEqual(out["values"]["asset"], authored["primary"]["asset"])
        self.assertEqual(out["values"]["fit"], "contain")
        self.assertEqual(out["values"]["intrinsicSize"], {"width": 384, "height": 192})
        self.assertEqual(out["pictureState"]["assetSha256"], authored["assets"]["wide-large"]["sha256"])

        unresolved = FakePicture(
            fit="CONTAIN",
            can_shrink=True,
            gfile=FakeGFile(HERE / "assets" / "wide-large.png"),
            paintable=FakePaintable(0, 0),
        )
        with self.assertRaises(RuntimeError):
            capture.extract_from_picture(unresolved, FIT_MAP)

    def test_realize_into_picture_configures_fresh_widget_and_validates_intrinsic_size(self):
        authored = capture.load_authored()
        plan = {
            "operation": "paint-picture",
            "fields": {
                "asset": authored["small"]["asset"],
                "fit": "scale-down",
                "intrinsicSize": {"width": 64, "height": 96},
            },
            "platformFields": {},
            "diagnostics": [],
        }
        pic = FakePicture()
        realized = capture.realize_into_picture(
            pic,
            plan,
            FIT_MAP,
            HERE / "assets",
            FakeGFile,
            can_shrink=True,
        )
        self.assertEqual(pic.get_content_fit(), "SCALE_DOWN")
        self.assertEqual(pic.get_can_shrink(), True)
        self.assertEqual(realized["appliedFields"]["fit"], "scale-down")
        self.assertEqual(realized["asset"]["assetKey"], "small-portrait")

        bad_size = {
            "operation": "paint-picture",
            "fields": {
                "asset": authored["small"]["asset"],
                "fit": "scale-down",
                "intrinsicSize": {"width": 384, "height": 192},
            },
        }
        with self.assertRaises(ValueError):
            capture.realize_into_picture(FakePicture(), bad_size, FIT_MAP, HERE / "assets", FakeGFile)

        bad_fit = {
            "operation": "paint-picture",
            "fields": {
                "asset": authored["small"]["asset"],
                "fit": "none",
                "intrinsicSize": {"width": 64, "height": 96},
            },
        }
        with self.assertRaises(ValueError):
            capture.realize_into_picture(FakePicture(), bad_fit, FIT_MAP, HERE / "assets", FakeGFile)


if __name__ == "__main__":
    unittest.main()
