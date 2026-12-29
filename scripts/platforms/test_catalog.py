import csv
import json
import tempfile
import unittest
from unittest.mock import patch
from pathlib import Path

from catalog import (INPUT_FILES, ROOT, build, canonical, check_inheritance, extract, generate, generic_inputs,
                     linked_bindings, native_inputs, native_values, properties, sdk_values, shared_types,
                     through_families, web_inputs, write_crosswalk)
from snapshot import apple_symbol, public_getters


class Inventory(unittest.TestCase):
    def test_concept_crosswalk_preserves_edges_and_unknowns(self):
        concepts = {name: {"directChromeCssInputNames": ["x"] if name == "a" else [],
                           "renderers": {}} for name in ("a", "b", "c")}
        rows = [("Web", "css", "x", "", "sheet", "a,b"),
                ("Web", "css", "y", "", "sheet", "unchecked"),
                ("Kit", "field", "View.x", "one", "sdk", "converter:a"),
                ("Kit", "field", "View.x", "two", "sdk", "converter:a")]
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            write_crosswalk(out, rows, concepts, {"Kit/View.x": {"property": "a", "kind": "px"}})
            with (out / "concept-inputs.csv").open(encoding="utf-8-sig") as f:
                links = list(csv.DictReader(f))
            self.assertEqual(len(links), 4)
            self.assertEqual(len({r["candidateId"] for r in links}), 3)
            self.assertEqual([(r["property"], r["relation"]) for r in links if r["platform"] == "Web"],
                             [("a", "direct"), ("b", "effective")])
            with (out / "concepts.csv").open(encoding="utf-8-sig") as f:
                self.assertEqual(list(csv.reader(f))[1:], [["a", "View.x", "x"],
                                                          ["b", "", "x"], ["c", "", ""]])

    def test_web_union_and_gaps(self):
        rows = list(web_inputs())
        self.assertEqual(len(rows), len({row[2] for row in rows}))
        matrix = json.loads((ROOT / "rules/support-matrix.v1.json").read_text())
        self.assertEqual({row[2] for row in rows if row[-1] == "unmapped"},
                         {gap["cssProperty"] for gap in matrix["styleGaps"]})
        self.assertIn("opacity", next(row[-1] for row in rows if row[2] == "opacity"))

    def test_overloads_and_owners(self):
        rows = list(extract("compose.txt", """package @Annotation example.ui {
  public final class Example {
    method public static void alpha(receiver androidx.compose.ui.Modifier, float alpha);
    method public static void alpha(receiver androidx.compose.ui.Modifier, double alpha);
  }
  public final class Color {
    property public float alpha;
  }
}"""))
        modifiers = [r for r in rows if r[1] == "modifier"]
        self.assertEqual(len(set(modifiers)), 2)
        self.assertEqual(modifiers[0][2], "example.ui.Example.alpha")
        self.assertIn(("Compose", "property", "example.ui.Color.alpha", ""), rows)

    def test_methods_need_the_declared_android_owner_and_signature(self):
        page = ('<meta itemprop="name" content="android.widget.TextView" />'
                '<h3 class="api-name" id="setWidth(int)">'
                '<a href="#setHeight(int)">setHeight</a>')
        self.assertEqual(list(extract("android-text-view.html", page)), [
            ("Android", "method", "android.widget.TextView.setWidth", "setWidth(int)")])
        for bad in [page + page, page.replace("TextView", "View")]:
            with self.assertRaisesRegex(ValueError, "owner"):
                list(extract("android-text-view.html", bad))

    def test_inherited_links_need_one_indexed_origin_and_the_right_member(self):
        page = ('<title>Child class - material library - Dart API</title>'
                '<dt id="color" class="property inherited">'
                '<span class="name"><a href="material/Base/color.html">color</a>')
        row, = extract("flutter-Child.html", page)
        self.assertEqual(row[2], "material.Child.color")
        child = ("Flutter", "dartdoc-3", "material.Child", "material/Child-class.html")
        base = ("Flutter", "dartdoc-16", "material.Base.color", "material/Base/color.html")
        other = ("Flutter", "dartdoc-16", "material.Other.color", "material/Other/color.html")
        check_inheritance([child, base, row])
        for bad in [[child, other, row], [base, row], [child, base, row, other, (*row[:3], other[3])],
                    [child, base, (*row[:2], "material.Child.width", row[3])],
                    [child, base, row, (*other[:3], base[3])],
                    [child, base, row, ("Flutter", "dartdoc-16", row[2], "material/Child/color.html")]]:
            with self.assertRaises(ValueError):
                check_inheritance(bad)
        with self.assertRaisesRegex(ValueError, "receiver"):
            list(extract("flutter-Other.html", page))

    def test_kotlin_getter_needs_public_facade_metadata_and_matching_source(self):
        method = "  public static final T getLocalSize();"
        metadata = ('  Compiled from "Size.kt"\npublic final class pkg.SizeKt\n' + method +
                    '\nkotlin.Metadata(\n k=2\n d2=["LocalSize","getLocalSize"]\n)')
        owner = "pkg.SizeKt"
        self.assertEqual(list(public_getters(owner, metadata)), [(owner, "LocalSize", "getLocalSize()")])
        for stale in [metadata.replace("public static", "private static"), metadata.replace('"LocalSize"', '"other"')]:
            self.assertEqual(list(public_getters(owner, stale)), [])
        for bad in [metadata.replace("k=2", "k=1"), metadata.replace("Size.kt", "Other.kt"), metadata + "\n" + method]:
            with self.assertRaises(ValueError):
                list(public_getters(owner, bad))
        with tempfile.TemporaryDirectory() as tmp, patch("catalog.web_inputs", return_value=[]):
            path = Path(tmp)
            (path / "material3-accessors.csv").write_text("pkg.SizeKt,LocalSize,getLocalSize()\n")
            doc = path / "material3.html"
            link = 'href="https://cs.android.com/search?q=file:pkg/Size.kt+symbol:LocalSize"'
            doc.write_text(link)
            sources = ["material3-accessors.csv", doc.name]
            rows, hashes = build(path, sources, {})
            self.assertEqual(set(hashes), set(sources))
            self.assertEqual(rows[0][2], "pkg.SizeKt.LocalSize")
            with self.assertRaisesRegex(ValueError, "Stale Kotlin accessor"):
                list(extract("material3-accessors.csv", "pkg.SizeKt,LocalSize,getOther()"))
            doc.write_text(link.replace("Size.kt", "Other.kt"))
            with self.assertRaisesRegex(ValueError, "documented Kotlin source"):
                build(path, sources, {})

    def test_apple_imports_keep_extension_identity_and_availability(self):
        symbol = {"kind": {"identifier": "swift.type.property"},
                  "pathComponents": ["NSAttributedString", "Key", "superscript"],
                  "identifier": {"precise": "c:@NSSuperscriptAttributeName"},
                  "availability": [{"domain": "iOS", "isUnconditionallyUnavailable": True}]}
        self.assertIsNone(apple_symbol(symbol, "iOS"))
        record = ",".join(apple_symbol(symbol, "macOS"))
        self.assertEqual(list(extract("macosx-AppKit-symbols.csv", record)), [
            ("macOS", "swift.type.property", "AppKit.NSAttributedString.Key.superscript",
             "c:@NSSuperscriptAttributeName")])
        with self.assertRaisesRegex(ValueError, "Unknown Apple SDK"):
            list(extract("other-AppKit-symbols.csv", record))

    def test_references(self):
        fixtures = [
            ("html.json", '{"elements":[{"name":"main","href":"test"}]}', "html.main"),
            ("svg.html", 'class="element-name">‘<a href="example"><span>path</span>', "svg.path"),
            ("gtk.json", '{"symbols":[{"type":"property","type_name":"Widget","name":"opacity"}]}', "Widget.opacity"),
            ("gtk.html", "<tr><td><code>color</code></td>", "Gtk.color"),
            ("android.html", '<h3 class="api-name" id="paddingTop">', "R.attr.paddingTop"),
            ("widgets.html", 'href="/reference/android/widget/TextView"', "android.widget.TextView"),
            ("flutter.json", '[{"qualifiedName":"widgets.Image.width","kind":16,"href":"widgets/Image/width.html"}]', "widgets.Image.width"),
            ("rn.js", "type ____LayoutStyle_Internal = Readonly<{\n  width?: number,\n}>;", "ViewStyle.width"),
            ("macosx-AppKit.csv", "property,NSView.alphaValue,id", "AppKit.NSView.alphaValue"),
            ("iphonesimulator-UIKit.csv", "swift.property,UIView.alpha,id", "UIKit.UIView.alpha"),
            ("qt-item.html", 'id="opacity-prop"', "Item.opacity"),
            ("win-element.html", 'href="microsoft.ui.xaml.uielement.opacity?view=v">Opacity</a>', "UIElement.Opacity"),
            ("style.rs", "pub struct Style {\n    pub opacity: f32,\n}\npub struct TextStyle {\n}", "Style.opacity"),
        ]
        for name, data, path in fixtures:
            with self.subTest(name=name):
                self.assertEqual([row[2] for row in extract(name, data)], [path])

    def test_native_inputs_resolve_to_their_defining_entry(self):
        entry = {"input": "Kit/A.width", "property": "width", "kind": "dp"}
        by = {"input": "Kit/L.extent", "writes": [{"kind": "dp", "by": {"input": "Kit/L.axis", "cases": {
            "x": {"property": "width"}, "y": {"property": "height"}, "z": None}}}]}
        file = {"platforms": [{"platform": "Kit",
                               "aliases": [{"as": "A.width", "on": "icon", "inputs": ["B.width"]}],
                               "bundles": [{"of": "A", "inputs": ["B.style"]}],
                               "unconverted": [{"reason": "context", "inputs": ["B.x"]}]}]}
        bindings, assessed = native_inputs({"entries": [entry, by]}, [file])
        self.assertIs(bindings["Kit/B.width"], entry)
        self.assertEqual(properties(bindings["Kit/B.style"]), [])
        self.assertEqual(properties(by), ["width", "height"])
        self.assertEqual(assessed, {"Kit/B.x": "context"})
        with self.assertRaisesRegex(ValueError, "Duplicate native input"):
            native_inputs({"entries": [entry, by]}, [file, file])
        file["platforms"][0]["aliases"][0]["as"] = "B.style"
        with self.assertRaisesRegex(ValueError, "Unknown defining input"):
            native_inputs({"entries": [entry, by]}, [file])

    def test_declared_names_and_generic_inputs(self):
        self.assertEqual(canonical("Compose", "a.SizeKt.width-3ABfNKs"), "a.SizeKt.width")
        self.assertEqual(canonical("Compose", "a.ShadowKt.shadow-s4CzXII$default"), "a.ShadowKt.shadow")
        self.assertEqual(canonical("Android", "R.attr.x-3ABfNKs"), "R.attr.x-3ABfNKs")
        registry = {"entries": [{"input": "Kit/A.x", "generic": True}, {"input": "Kit/A.y"}]}
        files = [{"platforms": [{"platform": "Kit", "aliases": [{"as": "A.x", "generic": True, "inputs": ["B.x"]}]}]}]
        self.assertEqual(generic_inputs(registry, files), {"Kit/A.x", "Kit/B.x"})
        self.assertEqual(native_values([{"platforms": [{"platform": "Kit", "values": [{"values": {"A.one": 1}}],
                                                        "calls": {"A.make": {}}}]}]), {"Kit/A.one", "Kit/A.make"})

    def test_shared_types_values_and_group_parts(self):
        files = [{"families": [{"from": "A/Kit.Text", "types": ["A/Kit.Label", "B/Kit.Text"]}], "platforms": [
            {"platform": "B", "aliases": [{"as": "Kit.Text.size", "from": "A", "inputs": ["Kit.Big.size"]}]}]}]
        entry = {"input": "A/Kit.Text.size", "property": "width", "also": ["height"], "kind": "frame"}
        bindings, _ = native_inputs({"entries": [entry]}, files)
        self.assertIs(bindings["B/Kit.Big.size"], entry)
        self.assertEqual(properties(entry), ["width", "height"])
        families = shared_types(files)
        # A type of another platform reaches the defining one through two steps.
        self.assertEqual(through_families("A/Kit.Label.size", families, bindings.__contains__), "A/Kit.Text.size")
        self.assertEqual(through_families("B/Kit.Text.size", families, bindings.__contains__), "A/Kit.Text.size")
        self.assertEqual(through_families("B/Kit.Texture.size", families, bindings.__contains__), "B/Kit.Texture.size")
        values = native_values([
            {"platforms": [{"platforms": ["A", "B"], "cases": [{"type": "W", "names": ["bold"]}],
                            "makers": [{"make": "rgb", "inputs": ["C.init()"], "each": {"C.red()": {}}}],
                            "same": {"C.crimson": "C.red()"}}]},
            {"platforms": {"A": {"colors": {"C.rows[0]": {}, "C.rows[1]": {}}, "numbers": {"F.size": 17, "F.auto": 3e38}}}}])
        self.assertEqual(values, {p + n for p in ("A/", "B/") for n in ("W.bold", "C.init()", "C.red()", "C.crimson")}
                         | {"A/C.rows", "A/F.size"})

    def test_repository_inputs_are_unique(self):
        registry = json.loads((ROOT / "rules/input/native.v1.json").read_text())
        bindings, assessed = native_inputs(registry, [json.loads(f.read_text()) for f in INPUT_FILES])
        self.assertFalse(bindings.keys() & assessed.keys())
        self.assertGreater(len(bindings), len(registry["entries"]))

    def test_measurements_do_not_hide_registered_sdk_values(self):
        self.assertIn("iOS/SwiftUICore.Color.accentColor", sdk_values())

    def test_routes_follow_each_spelling_without_changing_the_shared_entry(self):
        entry = {"property": "left", "kind": "dp"}
        bindings = {"Kit/A.x": entry, "Kit/B.x": entry}
        rows = [{"property": "right", "sourceInputs": {"Kit": ["Kit/A.x"]}},
                {"property": "left", "sourceInputs": {"Kit": list(bindings), "Web": ["left"]}}]
        linked = linked_bindings(bindings, rows)
        self.assertEqual(properties(linked["Kit/A.x"]), ["left", "right"])
        self.assertEqual(properties(linked["Kit/B.x"]), ["left"])
        self.assertEqual(properties(entry), ["left"])
        with self.assertRaisesRegex(ValueError, "Stale native support matrix"):
            linked_bindings(bindings, rows[:1])

    def test_catalog_matches_all_native_routes_including_color_only_parts(self):
        registry = json.loads((ROOT / "rules/input/native.v1.json").read_text())
        bindings, _ = native_inputs(registry, [json.loads(f.read_text()) for f in INPUT_FILES])
        rows = json.loads((ROOT / "rules/support-matrix.v1.json").read_text())["modelProperties"]
        linked = linked_bindings(bindings, rows)
        self.assertEqual({(name, p) for name, binding in linked.items() for p in properties(binding)},
                         {(name, row["property"]) for row in rows
                          for platform, names in row["sourceInputs"].items() if platform != "Web"
                          for name in names})
        self.assertEqual(properties(linked["Android/R.attr.focusedSearchResultHighlightColor"]), ["background"])
        self.assertEqual(properties(linked["Android/R.attr.textColorHighlight"]), ["background"])
        self.assertIn("fillLayers", properties(linked["Android/R.attr.background"]))

    def test_missing_sdk_names_still_fail_and_keep_diagnostics_separate(self):
        with tempfile.TemporaryDirectory() as tmp, patch("catalog.build", return_value=([], {})):
            out = Path(tmp)
            with self.assertRaisesRegex(ValueError, "Bindings missing from SDK snapshots"):
                generate(out, out)
            self.assertFalse((out / "catalog.csv").exists())
            self.assertIn("Android/R.attr.statusBarColor", (out / "incomplete/missing.txt").read_text().splitlines())
            self.assertTrue((out / "incomplete/bindings.csv").is_file())
            hashes = json.loads((out / "incomplete/sources.json").read_text())
            self.assertIn("rules/input/native-values/apple-font-traits.v1.json", hashes)
            self.assertIn("rules/input/native-values/apple-system-font.v1.json", hashes)

    def test_fail_on_markup_drift(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "android.html"
            path.write_text("<html>moved</html>")
            with self.assertRaisesRegex(ValueError, "No API records"):
                build(Path(tmp), [path.name], {})


if __name__ == "__main__":
    unittest.main()
