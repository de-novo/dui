import json
import tempfile
import unittest
from pathlib import Path

from catalog import ROOT, build, extract, web_inputs


class Inventory(unittest.TestCase):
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

    def test_fail_on_markup_drift(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "android.html"
            path.write_text("<html>moved</html>")
            with self.assertRaisesRegex(ValueError, "No API records"):
                build(Path(tmp), [path.name], {})


if __name__ == "__main__":
    unittest.main()
