#!/usr/bin/env python3
"""Synthetic stages for the neutral invalidation transcription."""

import unittest

import cause


def location(path, start=0, end=1):
    return {"file": path, "line": 1, "column": 1, "start": start, "end": end}


def text_node(node_id, value):
    return {"kind": "text", "id": node_id, "parts": [{"kind": "literal", "value": {"kind": "string", "value": value}}], "location": location("x")}


def element(node_id, children, style=None):
    node = {"kind": "element", "id": node_id, "tag": "div", "children": children, "location": location("x")}
    if style:
        node["style"] = style
    return node


def instance(node_id, component, children=None):
    return {
        "kind": "instance",
        "id": node_id,
        "component": component,
        "children": children or [],
        "location": location("x"),
    }


def component(component_id, path, root):
    return {"id": component_id, "name": component_id.split("#")[-1], "location": location(path), "root": root}


def source_file(path, digest, imports=None):
    item = {"path": path, "language": "typescript", "sha256": digest}
    if imports:
        item["imports"] = imports
    return item


def screen(screen_id, root):
    return {
        "id": screen_id,
        "name": screen_id,
        "component": root,
        "origin": "syntax",
        "location": location("x"),
    }


def model(files, components, screens):
    return {"files": files, "components": components, "screens": screens}


BUTTON = cause.BUTTON
FORBIDDEN = cause.FORBIDDEN
ROUTE = cause.ROUTE_COMPONENT
EDIT = cause.EDITED_FILE
BUTTON_FILE = "src/components/ui/button.tsx"
ROUTE_FILE = "src/routes/_authenticated/errors/$error.tsx"


def style_decl(start):
    return [{"property": "color", "value": "red", "location": location(EDIT, start, start + 4)}]


class StageTests(unittest.TestCase):
    def test_reverse_closure_walks_importers(self):
        old = {"a": [], "b": ["a"], "c": ["b"]}
        found = cause.reverse_closure(old, old, {"a"})
        self.assertEqual(found, {"a", "b", "c"})

    def test_inherited_walk_inserts_button_and_the_extra_screen(self):
        button = component(BUTTON, BUTTON_FILE, element("b-root", [text_node("b-text", "Go")]))
        before_forbidden = component(
            FORBIDDEN,
            EDIT,
            element("f-root", [instance("use-button", BUTTON)], style_decl(10)),
        )
        after_forbidden = component(
            FORBIDDEN,
            EDIT,
            element("f-root", [instance("use-button", BUTTON), text_node("label", "Trace")], style_decl(28)),
        )
        route = component(ROUTE, ROUTE_FILE, element("r-root", [instance("use-forbidden", FORBIDDEN)]))
        other = component("pkg#Other", "pkg/other.tsx", element("o-root", [instance("use-button-2", BUTTON)]))
        files_before = [
            source_file(EDIT, "aa", []),
            source_file(BUTTON_FILE, "bb", []),
            source_file(ROUTE_FILE, "cc", [EDIT]),
            source_file("pkg/other.tsx", "dd", []),
        ]
        files_after = [
            source_file(EDIT, "ab", []),
            source_file(BUTTON_FILE, "bb", []),
            source_file(ROUTE_FILE, "cc", [EDIT]),
            source_file("pkg/other.tsx", "dd", []),
        ]
        screens = [
            screen("route:/403", FORBIDDEN),
            screen("route:/apps", "pkg#Other"),
        ]
        before = model(files_before, [button, before_forbidden, route, other], screens)
        after = model(files_after, [button, after_forbidden, route, other], screens)
        stages = cause.neutral_stages(before, after, [EDIT])
        independent = cause.independent_attribution(before, after, [EDIT])
        self.assertEqual(stages["button"]["insertedBy"], "inherited-walk")
        self.assertEqual(stages["button"]["from"], FORBIDDEN)
        self.assertEqual(stages["button"]["path"][0]["component"], FORBIDDEN)
        self.assertEqual(stages["button"]["path"][-1]["component"], BUTTON)
        self.assertFalse(stages["button"]["sharedInserted"])
        self.assertIn(ROUTE, stages["sharedInserts"])
        self.assertNotIn(BUTTON, stages["routeComponents"])
        self.assertEqual(stages["screensDependingOnButton"], ["route:/apps"])
        self.assertIn("route:/403", stages["screensWithoutButton"])
        self.assertEqual(cause.compare_attributions(stages, independent)["insertedByAgrees"], True)
        self.assertEqual(independent["pathways"], ["inherited-walk"])
        self.assertTrue(cause.compare_attributions(stages, independent)["finalSetAloneDistinguishes"])

    def test_shared_importer_inserts_button_when_the_style_gate_is_closed(self):
        button = component(BUTTON, BUTTON_FILE, element("b-root", [text_node("b-text", "Go")]))
        forbidden_before = component(FORBIDDEN, EDIT, element("f-root", [text_node("label", "Access")]))
        forbidden_after = component(FORBIDDEN, EDIT, element("f-root", [text_node("label", "Trace")]))
        files_before = [
            source_file(EDIT, "aa", []),
            source_file(BUTTON_FILE, "bb", [EDIT]),
        ]
        files_after = [
            source_file(EDIT, "ab", []),
            source_file(BUTTON_FILE, "bb", [EDIT]),
        ]
        screens = [screen("route:/apps", BUTTON), screen("route:/403", FORBIDDEN)]
        before = model(files_before, [button, forbidden_before], screens)
        after = model(files_after, [button, forbidden_after], screens)
        stages = cause.neutral_stages(before, after, [EDIT])
        independent = cause.independent_attribution(before, after, [EDIT])
        self.assertEqual(stages["reason"], "neutral-fact-and-shared")
        self.assertEqual(stages["styleGate"], [])
        self.assertEqual(stages["button"]["insertedBy"], "shared-importer")
        self.assertEqual(stages["screensDependingOnButton"], ["route:/apps"])
        self.assertEqual(independent["pathways"], ["shared-importer"])
        self.assertTrue(cause.compare_attributions(stages, independent)["buttonScreensAgree"])

    def test_both_pathways_name_the_inherited_walk_as_the_insert(self):
        button = component(BUTTON, BUTTON_FILE, element("b-root", [text_node("b-text", "Go")]))
        before_forbidden = component(
            FORBIDDEN,
            EDIT,
            element("f-root", [instance("use-button", BUTTON)], style_decl(4)),
        )
        after_forbidden = component(
            FORBIDDEN,
            EDIT,
            element("f-root", [instance("use-button", BUTTON)], style_decl(9)),
        )
        files_before = [source_file(EDIT, "aa"), source_file(BUTTON_FILE, "bb", [EDIT])]
        files_after = [source_file(EDIT, "ab"), source_file(BUTTON_FILE, "bb", [EDIT])]
        screens = [screen("route:/apps", BUTTON)]
        before = model(files_before, [button, before_forbidden], screens)
        after = model(files_after, [button, after_forbidden], screens)
        stages = cause.neutral_stages(before, after, [EDIT])
        independent = cause.independent_attribution(before, after, [EDIT])
        agreement = cause.compare_attributions(stages, independent)
        self.assertEqual(stages["button"]["insertedBy"], "inherited-walk")
        self.assertTrue(stages["button"]["sharedAlreadyPresent"])
        self.assertFalse(stages["button"]["sharedInserted"])
        self.assertEqual(independent["pathways"], ["inherited-walk", "shared-importer"])
        self.assertTrue(agreement["insertedByAgrees"])
        self.assertFalse(agreement["finalSetAloneDistinguishes"])

    def test_changed_facts_insert_button_before_either_later_step(self):
        before_button = component(BUTTON, BUTTON_FILE, element("b-root", [text_node("b-text", "Go")]))
        after_button = component(BUTTON, BUTTON_FILE, element("b-root", [text_node("b-text", "Stop")]))
        files_before = [source_file(BUTTON_FILE, "aa")]
        files_after = [source_file(BUTTON_FILE, "ab")]
        screens = [screen("route:/apps", BUTTON)]
        before = model(files_before, [before_button], screens)
        after = model(files_after, [after_button], screens)
        stages = cause.neutral_stages(before, after, [BUTTON_FILE])
        independent = cause.independent_attribution(before, after, [BUTTON_FILE])
        self.assertEqual(stages["button"]["insertedBy"], "changed-facts")
        self.assertEqual(independent["pathways"], ["changed-facts"])
        self.assertEqual(stages["screensDependingOnButton"], ["route:/apps"])

    def test_style_inside_a_branch_does_not_open_the_gate(self):
        button = component(BUTTON, BUTTON_FILE, text_node("b-text", "Go"))
        before_root = {
            "kind": "branch",
            "id": "arm",
            "on": {"kind": "literal", "value": {"kind": "boolean", "value": True}},
            "arms": [{"children": [element("styled", [], style_decl(1)), instance("use-button", BUTTON)]}],
            "location": location(EDIT),
        }
        after_root = {
            "kind": "branch",
            "id": "arm",
            "on": {"kind": "literal", "value": {"kind": "boolean", "value": True}},
            "arms": [{"children": [element("styled", [], style_decl(8)), instance("use-button", BUTTON)]}],
            "location": location(EDIT),
        }
        before = model(
            [source_file(EDIT, "aa"), source_file(BUTTON_FILE, "bb")],
            [button, component(FORBIDDEN, EDIT, before_root)],
            [screen("route:/apps", BUTTON)],
        )
        after = model(
            [source_file(EDIT, "ab"), source_file(BUTTON_FILE, "bb")],
            [button, component(FORBIDDEN, EDIT, after_root)],
            [screen("route:/apps", BUTTON)],
        )
        stages = cause.neutral_stages(before, after, [EDIT])
        self.assertEqual(stages["styleGate"], [])
        self.assertEqual(stages["button"]["insertedBy"], "absent")
        self.assertNotIn(BUTTON, stages["components"])
        self.assertEqual(stages["screensDependingOnButton"], [])
        # The instance walk can still see Button. The gate is what keeps it out.
        self.assertIn(BUTTON, cause.collect_component(cause.by_id(after), FORBIDDEN))

    def test_collect_includes_a_missing_start(self):
        self.assertEqual(cause.collect_component({}, "missing#Id"), ["missing#Id"])


if __name__ == "__main__":
    unittest.main()
