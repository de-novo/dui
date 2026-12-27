"""Synthetic SDK records only. No installed toolkits, source snapshots or I/O outside the test."""
from hashlib import sha256
import io
import json
from pathlib import Path
import tarfile
from tempfile import TemporaryDirectory
import unittest
from zipfile import ZipFile

from . import android, apple, bytecode, collect, compose, desktop, fact, gir, sheets


def archive(files):
    stream = io.BytesIO()
    with ZipFile(stream, "w") as package:
        for name, text in files.items():
            package.writestr(name, text)
    return stream.getvalue()


def package(files, compression="gz"):
    stream = io.BytesIO()
    with tarfile.open(fileobj=stream, mode="w:" + compression) as out:
        for name, text in files:
            info = tarfile.TarInfo(name)
            info.size = len(text.encode())
            out.addfile(info, io.BytesIO(text.encode()))
    return stream.getvalue()


class WebAndDesktop(unittest.TestCase):
    def test_webref_aliases_descriptors_and_pseudos_remain_distinct(self):
        def read(*properties):
            data = {"properties": list(properties), "functions": [], "types": [],
                    "atrules": [{"name": "@rule", "href": "r", "descriptors": [{"name": "space"}]}],
                    "selectors": [{"name": ":cond", "href": "s"}]}
            return list(sheets.css(package([("package/css.json", json.dumps(data))])))

        prop = {"name": "space", "href": "r#p", "initial": 0, "inherited": False,
                "syntax": "<length>", "longhands": ["x", "y"]}
        alias = {"name": "old", "href": "r#old", "legacyAliasOf": "space"}
        original, legacy, rule, descriptor, selector = read(prop, alias)
        self.assertEqual(rule.kind, "css-at-rule")
        self.assertIs(original.attributes["inherited"], False)
        self.assertEqual(original.attributes["initial"], 0)
        self.assertEqual(original.attributes["longhands"], ["x", "y"])
        self.assertEqual(legacy.attributes["legacyAliasOf"], "space")
        self.assertEqual(descriptor.path, "@rule/space")
        self.assertEqual(selector.kind, "css-selector")
        with self.assertRaises(ValueError):
            read(alias)
        with self.assertRaises(ValueError):
            read(prop, prop)
        with self.assertRaises(ValueError):
            list(sheets.css(package([("package/css.json", "{}")] * 2)))

    def test_qml_preserves_exported_receivers_grouped_values_and_resetters(self):
        text = """Module {
    Component {
        name: "Type"
        exports: ["QtQuick/Item 6.0", "QtQuick/Item 6.1"]
        prototype: "Parent"
        Enum { name: "Side"; values: ["Left", "Right"] }
        Property {
            name: "side"
            type: "Side"
            reset: "restore"
            isReadonly: false
            revision: 0
        }
    }
}
"""
        data = archive({"PySide6/Qt/qml/QtQuick/Controls/x.qmltypes": text, "other.qmltypes": text})
        owner, group, prop = desktop.qt(data)
        self.assertEqual(owner.attributes["prototype"], "Parent")
        self.assertEqual(group.attributes["values"], ["Left", "Right"])
        self.assertEqual(prop.attributes["receivers"], ["QtQuick/Item"])
        self.assertEqual(prop.attributes["isReadonly"], "false")
        self.assertEqual(prop.attributes["reset"], "restore")
        self.assertEqual(prop.attributes["revision"], "0")
        with self.assertRaises(ValueError):
            list(desktop.qml_file("x", text.replace("        Property", "  Property")))

    def test_winui_identifier_requires_documentation_and_corresponding_member(self):
        content = """<doc><members>
        <member name="P:Microsoft.UI.Xaml.Box.Pad"><summary>Gets or sets the size.</summary></member>
        <member name="P:Microsoft.UI.Xaml.Box.PadProperty"><summary>Identifies the Pad dependency property.</summary></member>
        <member name="P:Microsoft.UI.Xaml.Box.Inset"/>
        <member name="P:Microsoft.UI.Xaml.Box.InsetProperty"/>
        <member name="P:Microsoft.UI.Xaml.Box.IsolatedProperty"><summary>Identifies a property.</summary></member>
        <member name="M:Microsoft.UI.Xaml.Box.Set(System.Int32)"/>
        <member name="M:Microsoft.UI.Xaml.Box.Set(System.Single)"/>
        <member name="P:Elsewhere.Box.Pad"/>
        </members></doc>"""
        data = archive({"lib/Microsoft.WinUI.xml": content})
        pad, alias, _, unconfirmed, orphan, int_set, float_set = desktop.winui(data)
        self.assertEqual(pad.attributes["access"], "get/set")
        self.assertEqual(alias.kind, "winui-identifier")
        self.assertEqual(alias.attributes["pairedProperty"], pad.path)
        self.assertEqual(orphan.kind, "winui-property")
        self.assertNotIn("pairedProperty", unconfirmed.attributes)
        self.assertEqual(int_set.path, float_set.path)
        self.assertNotEqual(int_set.identity, float_set.identity)

    def test_gtk_css_gir_and_flags_preserve_distinct_member_sites(self):
        docs = """## GTK CSS Properties
| Property | Spec |
|:-----|:-----|
| stretch | [A](https://example.org/spec) |
| stretch | [B](https://example.org/value) |
## Media Queries
| dark | device |
"""
        path = "gtk-4.24.2/docs/reference/gtk/css-properties.md"
        a, b, media = sheets.gtk_sheet(package([(path, docs)], "xz"))
        self.assertEqual(a.path, b.path)
        self.assertNotEqual(a.identity, b.identity)
        self.assertEqual(media.kind, "gtk-media")
        xml = b"""<repository xmlns="http://www.gtk.org/introspection/core/1.0">
        <namespace name="Gtk" version="4.0">
        <class name="Box" parent="Widget"><property name="stretch" writable="1">
        <type name="Side"/></property></class>
        <bitfield name="Side"><member name="left" value="0"/></bitfield>
        </namespace></repository>"""
        box, prop, bits, flag = gir.gtk(xml)
        self.assertEqual((box.kind, bits.kind), ("gir-class", "gir-bitfield"))
        self.assertEqual(prop.attributes, {"writable": "1", "type": "Side", "prototype": "Widget",
                                           "types": [{"kind": "type", "name": "Side"}]})
        self.assertEqual(flag.attributes["value"], "0")
        with self.assertRaises(ValueError):
            list(gir.gtk(xml.replace(b"4.0", b"3.0")))

    def test_gir_uses_receiver_metadata_for_accessors_and_call_signatures(self):
        data = b"""<repository xmlns="http://www.gtk.org/introspection/core/1.0"
          xmlns:c="http://www.gtk.org/introspection/c/1.0"
          xmlns:glib="http://www.gtk.org/introspection/glib/1.0">
          <namespace name="Gtk" version="4.0">
            <class name="Box" c:type="GtkBox">
              <method name="set_side" glib:set-property="side" c:identifier="gtk_box_set_side">
                <return-value><type name="none"/></return-value>
                <parameters><instance-parameter name="self"><type name="Box"/></instance-parameter>
                  <parameter name="value"><array length="1"><type name="Side"/></array></parameter>
                </parameters>
              </method>
              <method name="get_other" glib:get-property="side"/>
              <property name="side" setter="set_side" getter="get_side"><type name="Side"/></property>
              <glib:signal name="changed" when="first"/>
            </class>
            <record name="BoxClass" glib:is-gtype-struct-for="Box">
              <method name="add_rule" c:identifier="gtk_box_class_add_rule"/>
            </record>
            <glib:boxed glib:name="Layout"/>
            <enumeration name="Failure" glib:error-domain="failure-error"/>
          </namespace>
        </repository>"""
        rows = {r.path: r for r in gir.gtk(data)}
        setter = rows["Box.set_side"].attributes
        self.assertTrue(setter["setPair"])
        self.assertFalse(rows["Box.get_other"].attributes["getPair"])
        self.assertEqual(setter["identifier"], "gtk_box_set_side")
        self.assertEqual(setter["instance"]["name"], "self")
        self.assertEqual(setter["parameters"][0]["types"][0]["children"][0]["name"], "Side")
        self.assertEqual(setter["returns"]["types"][0]["name"], "none")
        self.assertEqual(rows["Box.changed"].kind, "gir-signal")
        self.assertEqual(rows["BoxClass.add_rule"].kind, "gir-class-method")
        self.assertEqual(rows["BoxClass.add_rule"].attributes["classFor"], "Box")
        self.assertEqual(rows["Layout"].kind, "gir-boxed")
        self.assertEqual(rows["Failure"].kind, "gir-domain")
        with self.assertRaises(ValueError):
            list(gir.gtk(data.replace(b'<method name="get_other"', b'<unknown name="get_other"')))

    def test_gtk_index_retains_conflicting_c_identifiers(self):
        row = {"name": "set_side", "type": "method", "type_name": "Box", "ident": "gtk_box_set_side"}
        with TemporaryDirectory() as directory:
            file = Path(directory) / "gtk.json"
            file.write_text(json.dumps({"symbols": [row, dict(row, type_name="Frame"),
                                                   dict(row, ident="gtk_other_set_side")]}))
            result = gir.catalog_attributes(Path(directory))
        self.assertEqual(result["method", "Box.set_side"], {"ambiguous": True})
        self.assertEqual(result["method", "Frame.set_side"], {"cSymbol": "gtk_box_set_side"})

    def test_gpui_highlights_and_conditional_fields(self):
        structs = ("Style", "TextStyle", "HighlightStyle", "BoxShadow", "GridTemplate",
                   "UnderlineStyle", "StrikethroughStyle")
        code = "".join("pub struct " + name + " {\n    #[cfg(test)]\n    pub one: A,\n"
                       "    pub two: B,\n}\n" for name in structs)
        code += "pub enum Axis {\n    X,\n    Y(Length),\n}\n"
        rows = {r.path: r for r in sheets.gpui(code.encode())}
        self.assertEqual(rows["Style.one"].attributes["condition"], "#[cfg(test)]")
        self.assertNotIn("condition", rows["Style.two"].attributes)
        self.assertEqual(rows["HighlightStyle.one"].kind, "gpui-highlight")
        self.assertEqual(rows["BoxShadow.one"].kind, "gpui-component")
        self.assertEqual(rows["Axis::Y"].kind, "gpui-variant")
        with self.assertRaises(ValueError):
            list(sheets.gpui(code.replace("pub struct Style", "pub struct New").encode()))


class Mobile(unittest.TestCase):
    def test_java_xml_reference_is_not_a_return_type(self):
        line = "src/android/Example.java\t7\tmethod\tandroid.Example$A\tsetMode\tint|float[]\tA_mode"
        link, = android.tags(line)
        self.assertEqual(link["parameters"], ["int", "float[]"])
        self.assertEqual(link["styleable"], "A_mode")
        self.assertEqual(link["owner"], "android.Example$A")
        with self.assertRaises(ValueError):
            list(android.tags(line.replace("method", "type")))
        partial, = android.tags(line.removesuffix("A_mode"))
        self.assertEqual(partial["styleable"], "")

    def test_javap_overloads_and_nonpublic_owner(self):
        text = """public class api.Part {
  public void setOffset(int);
    descriptor: (I)V
  public void setOffset(float);
    descriptor: (F)V
}
class api.Hidden {
  public int color;
    descriptor: I
}
"""
        names = {"api.Part", "api.Hidden"}
        owners, flags = {}, {}
        self.assertEqual(list(android.declarations(text, names, owners, flags)),
                         [("api.Part", "setOffset", "(I)V"), ("api.Part", "setOffset", "(F)V")])
        with self.assertRaises(ValueError):
            list(android.declarations(text.replace("    descriptor: (I)V", ""), names))
        with self.assertRaises(ValueError):
            list(android.declarations(text, names | {"api.Absent"}))
        self.assertEqual(list(owners), ["api.Part"])
        self.assertEqual(flags[("api.Part", "setOffset", "(I)V")], [])
        modifiers = {}
        list(android.declarations(text.replace("public void", "public static final void"),
                                  names, qualifiers=modifiers))
        self.assertEqual(modifiers[("api.Part", "setOffset", "(F)V")], ["final", "static"])

    def test_android_attribute_scope_and_multiple_sites(self):
        contents = {"attrs": """<attr name="tone" format="enum">
            <enum name="dim" value="2"/></attr>
            <declare-styleable name="Card"><attr name="tone"/></declare-styleable>""",
                    "attrs_car": '<attr name="private"/>',
                    "attrs_manifest": '<attr name="theme"/><attr name="tone"/>'}
        data = archive({f"sdk/data/res/values/{file}.xml": f"<resources>{text}</resources>"
                        for file, text in contents.items()})
        with ZipFile(io.BytesIO(data)) as sdk:
            manifest, tone = android.attributes(sdk, "sdk", {"theme", "tone"})
            self.assertEqual(manifest.kind, "android-manifest")
            self.assertEqual(tone.kind, "android-attr")
            sites = tone.attributes["declarations"]
            self.assertEqual(len(sites), 3)
            self.assertEqual(sites[0]["enum"], {"dim": "2"})
            self.assertEqual(sites[1]["owner"], "Card")
            with self.assertRaises(ValueError):
                list(android.attributes(sdk, "sdk", {"unavailable"}))

    def test_xml_domains_are_conditional_on_the_consumer(self):
        sites = [{"source": "attrs.xml", "owner": "A", "format": "reference|dimension"},
                 {"source": "attrs.xml", "owner": "B", "flag": {"a": "1", "b": "2"}},
                 {"source": "attrs.xml", "owner": "VectorDrawablePath"}]
        domain = android.xml_domain("strokeWidth", sites)
        self.assertEqual(domain["uses"], [0, 1, 2])
        self.assertIn("sp", domain["definitions"][0]["dimension"]["units"])
        self.assertNotIn("dimension", domain["definitions"][1])
        self.assertEqual(domain["definitions"][1]["flagSelection"], "bitwise-or")
        self.assertEqual(domain["rules"][1]["declaration"], 2)
        self.assertEqual(domain["rules"][1]["coordinates"], "viewport")
        self.assertEqual(android.xml_domain("fillAlpha", sites)["rules"], domain["rules"][:1])
        only = [{"source": "attrs_manifest.xml", "owner": "AndroidManifestLayout"}]
        self.assertEqual(android.xml_domain("defaultWidth", only)["rules"], [])

    def test_compose_hidden_owner_no_getter_and_unmatched_abi(self):
        row = "a.Owner$Nested\tPUBLIC\tval\tcolor\tPUBLIC\tgetColor:()I\t\tkotlin.Int"
        rec = ("archive\tone.aar\nclass\ta.Owner\tINTERNAL\ta.Owner\tCLASS\n"
               "class\ta.Owner$Nested\tPUBLIC\ta.Owner.Nested\tCLASS\n" + row)
        meta = compose.members(rec, ["one.aar"])["one.aar"]
        first = fact("compose-method", "method", "a.Owner$Nested#getColor:()I")
        other = fact("compose-method", "other", "other#other:()V")
        first, other = compose.decorate([first, other], meta)
        self.assertFalse(first.attributes["kotlin"]["public"])
        self.assertNotIn("kotlin", other.attributes)
        self.assertEqual(list(compose.decorate([], meta)), [])
        record = rec.replace("INTERNAL", "PUBLIC").replace("getColor:()I", "")
        implicit, = compose.decorate([], compose.members(record, ["one.aar"])["one.aar"])
        self.assertEqual(implicit.path, "a.Owner.Nested.color")
        self.assertTrue(implicit.attributes["kotlin"]["public"])
        with self.assertRaises(ValueError):
            compose.members(rec + "\n" + row, ["one.aar"])
        with self.assertRaises(ValueError):
            compose.members(rec, ["missing.aar"])

    def test_compose_does_not_guess_complex_signature(self):
        line = "    method public static api.Modifier stretch(receiver api.Modifier, optional float width);"
        parsed = compose.signature(line)
        self.assertEqual(parsed["arguments"], [{"type": "kotlin.Float", "name": "width", "optional": True}])
        self.assertEqual(parsed["receiver"], "api.Modifier")
        self.assertIsNone(compose.signature(line.replace("float", "T")))
        self.assertIsNone(compose.signature(line.replace("float", "api.List<api.Item>")))
        self.assertIsNone(compose.signature(line.replace("public", "@BytecodeOnly public")))
        self.assertIsNone(compose.signature(line.replace("public", "@InaccessibleFromKotlin public")))

    def test_compose_members_retain_their_declaring_type_and_abi_only_flags(self):
        rows = ["archive\tui.aar", "facade\ta.AKt\t2", "facade\ta.Bundle\t4",
                "facade\ta.Bundle__PartKt\t5", "class\ta.Shade\tPUBLIC\ta.Shade\tENUM_CLASS",
                "abi\ta.AKt\tread:()I\tsynthetic\tbridge\t", "abi\ta.Shade\tDARK:La/Shade;\t\t\tenum",
                "a.AKt\tPACKAGE\tfunction\tread\tPUBLIC\tread:()I\t\tkotlin.Int"]
        meta = compose.members("\n".join(rows), ["ui.aar"])["ui.aar"]
        sdk = [fact("compose-type", "a.Bundle", "a.Bundle"),
               fact("compose-method", "a.AKt.read", "a.AKt#read:()I"),
               fact("compose-field", "a.Shade.DARK", "a.Shade#DARK:La/Shade;")]
        group, method, constant = compose.decorate(sdk, meta)
        self.assertEqual(group.attributes["declaringClass"]["kind"], "MULTIFILE")
        self.assertEqual(meta.classes["a.Bundle__PartKt"]["kind"], "PART")
        self.assertEqual(method.attributes["declaringClass"]["kind"], "FILE")
        self.assertEqual(method.attributes["abiFlags"], ["synthetic", "bridge"])
        self.assertTrue(method.attributes["kotlin"]["public"])
        self.assertEqual(constant.attributes["abiFlags"], ["enum"])
        self.assertNotIn("kotlin", constant.attributes)
        for extra in [rows[3], rows[5], "facade\ta.Other\t3",
                      "abi\ta.Shade\tOTHER:I\t\tbridge\t", "abi\ta.Shade\tother:()I\t\t\tenum",
                      "abi\ta.AKt\tother:()I\tunknown\t\t", "class\ta.X\tPUBLIC\ta.Y\tCLASS",
                      "a.Missing\tPUBLIC\tval\tother\tPUBLIC\tgetOther:()I\t\tkotlin.Int"]:
            with self.subTest(extra=extra), self.assertRaises(ValueError):
                compose.members("\n".join([*rows, extra]), ["ui.aar"])
        self.assertIsNone(compose.public_owner("api.Missing$Nested", "PUBLIC", {}))

    def test_compose_binary_nested_classes_and_erasure(self):
        method = ("    method @BytecodeOnly public static api.Container.Inner! create("
                  "java.util.List<String!>!, api.Container$Inner[], double...);")
        field = "    field public static final api.Container.Inner? ITEM;"
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "compose-types.txt").write_text("package api {\n  public class Container.Inner {\n")
            (root / "compose.txt").write_text(method + "\n" + field)
            signatures = compose.catalog_attributes(root)
        self.assertEqual(signatures["compose.txt", sha256(method.encode()).hexdigest()],
                         {"descriptor": "(Ljava/util/List;[Lapi/Container$Inner;[D)Lapi/Container$Inner;"})
        self.assertEqual(signatures["compose.txt", sha256(field.encode()).hexdigest()],
                         {"descriptor": "Lapi/Container$Inner;"})
        self.assertEqual(bytecode.signature("    ctor @BytecodeOnly public Part(byte[][]);", {}),
                         "([[B)V")
        for invalid in ["int?", "T", "void", "void[]", "a.Unknown.Nested", "String<", "*", "byte foo"]:
            with self.subTest(invalid=invalid):
                self.assertIsNone(bytecode.signature(
                    f"    method @BytecodeOnly public void call({invalid});", {}))
        self.assertIsNone(bytecode.signature("    field @KotlinOnly public int width;", {}))
        self.assertIsNone(bytecode.signature("    method public int read();", {}))

    def test_apple_preserves_labels_owners_and_unavailable_symbols(self):
        symbol = {"kind": {"identifier": "swift.method"}, "identifier": {"precise": "usr"},
                  "availability": [{"domain": "iOS", "isUnconditionallyUnavailable": True}],
                  "pathComponents": ["Box", "size(_:)"], "declarationFragments": [
                      {"kind": "externalParam", "spelling": "_"},
                      {"kind": "typeIdentifier", "spelling": "CGFloat"}]}
        graph = {"symbols": [symbol], "relationships": [
            {"kind": "memberOf", "source": "usr", "target": "owner"}]}
        ios, = apple.facts(graph, "UI", "iOS")
        mac, = apple.facts(graph, "UI", "macOS")
        self.assertFalse(ios.attributes["available"])
        self.assertTrue(mac.attributes["available"])
        self.assertEqual(ios.attributes["owners"], [("memberOf", "owner")])
        self.assertEqual(mac.attributes["labels"], ["_"])
        self.assertEqual(mac.attributes["types"], ["CGFloat"])

    def test_apple_types_and_availability_are_not_inferred_from_spelling(self):
        typ = {"kind": "typeIdentifier", "spelling": "View", "preciseIdentifier": "view-id"}
        generic = {"kind": "genericParameter", "spelling": "T"}
        symbol = {"kind": {"identifier": "swift.method"}, "identifier": {"precise": "method-id"},
                  "pathComponents": ["Item", "draw(_:)"], "declarationFragments": [
                      {"kind": "keyword", "spelling": "func"}, generic],
                  "swiftExtension": {"constraints": [{"kind": "conformance", "lhs": "T", "rhs": "Shape"}]},
                  "functionSignature": {"returns": [typ], "parameters": [{"name": "_", "internalName": "item",
                                                                          "declarationFragments": [generic]}]}}
        item, = apple.facts({"symbols": [symbol], "relationships": [
            {"source": "method-id", "kind": "overrides", "target": "parent-id"}
        ]}, "Demo", "macOS")
        attrs = item.attributes
        self.assertEqual(attrs["parameters"][0]["types"], [{"name": "T", "generic": True}])
        self.assertEqual(attrs["returns"], [{"name": "View", "id": "view-id"}])
        self.assertEqual(attrs["swiftExtension"][0]["rhs"], "Shape")
        self.assertEqual(attrs["relations"], [("overrides", "parent-id")])
        self.assertEqual(attrs["keywords"], ["func"])
        self.assertNotIn("owners", attrs)
        self.assertNotIn("parameters", apple.signature({}))

    def test_flow_composition_syntax_and_platform_notes(self):
        code = """export type TextStyleProps = Readonly<{
  ...FontStyle,
  /** @platform ios */
  color?: ?Color,
  insets?: { x: number, y: number },
  // comment?: ?Foo,
}>;
type DangerouslyImpreciseTextStyle = Readonly<{
  noise?: ?Number,
}>;
"""
        spread, color, inset = sheets._flow_members(code, "flow")
        self.assertEqual(spread.attributes["includes"], ["FontStyle"])
        self.assertEqual(color.path, "TextStyle.color")
        self.assertEqual(color.attributes["platforms"], ["ios"])
        self.assertEqual(inset.attributes["declaredBy"], "TextStyleProps")
        self.assertNotIn("platforms", inset.attributes)
        self.assertEqual(inset.attributes["syntax"], "{ x: number, y: number }")
        with self.assertRaises(ValueError):
            list(sheets._flow_members(code.replace("color?: ?", "+color: ?"), "flow"))

    def test_local_output_requires_a_pinned_digest_and_complete_declaration(self):
        row = fact("dart-parameter", "Card.color", "file.dart#1", fieldFormal=True)
        data = (json.dumps(vars(row)) + "\n").encode()
        with TemporaryDirectory() as folder:
            path = Path(folder) / "sdk.jsonl"
            path.write_bytes(data)
            checked = collect.checked(path, sha256(data).hexdigest())
            self.assertEqual(list(collect.local_records(checked)), [row])
            path.write_bytes(data + data)
            with self.assertRaises(ValueError):
                collect.checked(path, sha256(data).hexdigest())
            with self.assertRaises(ValueError):
                list(collect.local_records(data.replace(b"file.dart#1", b"")))


if __name__ == "__main__":
    unittest.main()
