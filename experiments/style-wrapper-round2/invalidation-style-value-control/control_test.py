#!/usr/bin/env python3
"""Synthetic and frozen checks for the declaration-position intervention."""

import copy
import unittest

import control
import cause


def location(start):
    return {"file": cause.EDITED_FILE, "line": 1, "column": 1, "start": start, "end": start + 4}


def declaration(prop, value, start, text):
    return {
        "property": prop,
        "value": {"kind": "keyword", "value": value},
        "from": {"syntax": "class", "text": text, "location": location(start)},
    }


def element(node_id, children, style=None):
    node = {
        "kind": "element",
        "id": node_id,
        "tag": "div",
        "children": children,
        "location": location(0),
    }
    if style is not None:
        node["style"] = style
    return node


def instance(node_id, component_id):
    return {
        "kind": "instance",
        "id": node_id,
        "component": component_id,
        "children": [],
        "location": location(0),
    }


def text(node_id, value):
    return {
        "kind": "text",
        "id": node_id,
        "parts": [{"kind": "literal", "value": {"kind": "string", "value": value}}],
        "location": location(0),
    }


def component(component_id, path, root):
    return {
        "id": component_id,
        "name": component_id.split("#")[-1],
        "location": {"file": path, "line": 1, "column": 1, "start": 0, "end": 1},
        "root": root,
    }


def source_file(path, digest, imports=None):
    item = {"path": path, "language": "typescript", "sha256": digest}
    if imports:
        item["imports"] = imports
    return item


def screen(screen_id, root):
    return {"id": screen_id, "name": screen_id, "component": root, "origin": "syntax", "location": location(0)}


BUTTON = cause.BUTTON
FORBIDDEN = cause.FORBIDDEN
ROUTE = cause.ROUTE_COMPONENT
EDIT = cause.EDITED_FILE
BUTTON_FILE = "src/components/ui/button.tsx"
ROUTE_FILE = "src/routes/_authenticated/errors/$error.tsx"


def pair(before_style, after_style, before_text="Access Forbidden", after_text="Trace 1440 01"):
    button = component(BUTTON, BUTTON_FILE, element("b-root", [text("b-text", "Go")]))
    other = component("pkg#Other", "pkg/other.tsx", element("o-root", [instance("use-button-2", BUTTON)]))
    route = component(ROUTE, ROUTE_FILE, element("r-root", [instance("use-forbidden", FORBIDDEN)]))
    before_forbidden = component(
        FORBIDDEN,
        EDIT,
        element("f-root", [instance("use-button", BUTTON), text("label", before_text)], before_style),
    )
    after_forbidden = component(
        FORBIDDEN,
        EDIT,
        element("f-root", [instance("use-button", BUTTON), text("label", after_text)], after_style),
    )
    files_before = [
        source_file(EDIT, "aa"),
        source_file(BUTTON_FILE, "bb"),
        source_file(ROUTE_FILE, "cc", [EDIT]),
        source_file("pkg/other.tsx", "dd"),
    ]
    files_after = [
        source_file(EDIT, "ab"),
        source_file(BUTTON_FILE, "bb"),
        source_file(ROUTE_FILE, "cc", [EDIT]),
        source_file("pkg/other.tsx", "dd"),
    ]
    screens = [screen("route:/403", FORBIDDEN), screen("route:/apps", "pkg#Other")]
    before = {"files": files_before, "components": [button, before_forbidden, route, other], "screens": screens}
    after = {"files": files_after, "components": [button, after_forbidden, route, other], "screens": screens}
    return before, after


class ProjectionTests(unittest.TestCase):
    def test_projection_drops_only_the_declaration_source_position(self):
        original = declaration("color", "red", 10, "text-red")
        original["when"] = {"interaction": "hover"}
        projected = control.project_declaration(original)
        self.assertNotIn("location", projected["from"])
        self.assertEqual(projected["from"]["text"], "text-red")
        self.assertEqual(projected["from"]["syntax"], "class")
        self.assertEqual(projected["value"]["value"], "red")
        self.assertEqual(projected["when"], {"interaction": "hover"})
        self.assertIn("location", original["from"])

    def test_provenance_text_still_opens_the_gate(self):
        left = [declaration("direction", "column", 10, "flex-col")]
        right = [declaration("direction", "column", 10, "flex-col-renamed")]
        self.assertFalse(control.styles_equal_full(left, right))
        self.assertFalse(control.styles_equal_ignoring_positions(left, right))


class PolicyTests(unittest.TestCase):
    def test_shifted_positions_stop_fanning_out_and_keep_the_shared_importer(self):
        style = [declaration("color", "red", 10, "text-red")]
        moved = [declaration("color", "red", 7, "text-red")]
        before, after = pair(style, moved)
        compared = control.compare_policies(before, after)
        self.assertEqual(compared["old"]["styleGate"], [FORBIDDEN])
        self.assertEqual(compared["old"]["buttonInsertedBy"], "inherited-walk")
        self.assertEqual(compared["old"]["components"], sorted([BUTTON, FORBIDDEN, ROUTE]))
        self.assertIn("route:/apps", compared["old"]["screens"])
        self.assertEqual(compared["new"]["styleGate"], [])
        self.assertEqual(compared["new"]["reason"], "neutral-fact-and-shared")
        self.assertEqual(compared["new"]["buttonInsertedBy"], "absent")
        self.assertEqual(compared["new"]["sharedInserts"], [ROUTE])
        self.assertEqual(compared["componentsOnlyInOld"], [BUTTON])
        self.assertEqual(compared["screensOnlyInOld"], ["route:/apps"])
        self.assertIn("route:/403", compared["new"]["screens"])

    def test_a_value_change_fans_out_under_both_policies(self):
        before_style = [declaration("color", "red", 10, "text-red")]
        after_style = [declaration("color", "blue", 10, "text-red")]
        before, after = pair(before_style, after_style, "Same", "Same")
        compared = control.compare_policies(before, after)
        self.assertEqual(compared["old"]["styleGate"], [FORBIDDEN])
        self.assertEqual(compared["new"]["styleGate"], [FORBIDDEN])
        self.assertEqual(compared["old"]["components"], compared["new"]["components"])
        self.assertEqual(compared["old"]["screens"], compared["new"]["screens"])
        self.assertIn(BUTTON, compared["new"]["components"])
        self.assertEqual(compared["componentsOnlyInOld"], [])
        self.assertEqual(compared["screensOnlyInOld"], [])

    def test_direction_order_stays_relevant_when_positions_are_ignored(self):
        before_style = [
            declaration("direction", "row", 10, "flex"),
            declaration("direction", "column", 20, "flex-col"),
        ]
        after_style = [
            declaration("direction", "column", 20, "flex-col"),
            declaration("direction", "row", 10, "flex"),
        ]
        before, after = pair(before_style, after_style, "Same", "Same")
        compared = control.compare_policies(before, after)
        self.assertEqual(compared["old"]["styleGate"], [FORBIDDEN])
        self.assertEqual(compared["new"]["styleGate"], [FORBIDDEN])
        self.assertEqual(compared["old"]["components"], compared["new"]["components"])
        self.assertIn(BUTTON, compared["new"]["components"])
        self.assertTrue(control.styles_equal_ignoring_positions_and_order(before_style, after_style))
        discarded, discarded_independent = control.replay_named(before, after, "ignore-positions-and-order")
        self.assertEqual(discarded["styleGate"], [])
        self.assertNotIn(BUTTON, discarded["components"])
        self.assertEqual(control.affected(discarded, discarded_independent)["buttonInsertedBy"], "absent")


class FrozenModelTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.frozen = control.load_frozen_pair()
        cls.report = control.build_report(cls.frozen)

    def test_title_edit_drops_button_and_its_ten_screens(self):
        title = self.report["titleOnly"]
        plain = cause.neutral_stages(self.frozen["before"], self.frozen["after"], [cause.EDITED_FILE])
        self.assertEqual(title["old"]["components"], plain["components"])
        self.assertEqual(title["old"]["screens"], plain["screens"])
        self.assertEqual(title["old"]["reason"], "neutral-fact-and-inherited")
        self.assertEqual(title["old"]["components"], cause.HISTORICAL_COMPONENTS)
        self.assertEqual(title["old"]["screens"], cause.HISTORICAL_SCREENS)
        self.assertEqual(title["old"]["buttonInsertedBy"], "inherited-walk")
        self.assertEqual(title["positionDelta"]["locationDeltas"], [-3, 0])
        self.assertGreater(title["positionDelta"]["unequalStyleElements"], 0)
        self.assertEqual(
            title["positionDelta"]["equalOnceDeclarationPositionsAreIgnored"],
            title["positionDelta"]["unequalStyleElements"],
        )
        self.assertEqual(title["new"]["styleGate"], [])
        self.assertEqual(title["new"]["reason"], "neutral-fact-and-shared")
        self.assertEqual(title["new"]["buttonInsertedBy"], "absent")
        self.assertEqual(title["componentsOnlyInOld"], [BUTTON])
        self.assertEqual(title["componentsOnlyInNew"], [])
        self.assertEqual(title["screensOnlyInOld"], cause.HISTORICAL_BUTTON_SCREENS)
        self.assertEqual(title["screensOnlyInNew"], [])
        remaining = [screen for screen in cause.HISTORICAL_SCREENS if screen not in cause.HISTORICAL_BUTTON_SCREENS]
        self.assertEqual(title["new"]["screens"], remaining)
        self.assertEqual(title["new"]["components"], sorted([FORBIDDEN, ROUTE]))
        self.assertIn(ROUTE, title["new"]["sharedInserts"])
        self.assertTrue(title["mappedDeclarationPositionsAloneMatchTheIntervention"])
        self.assertTrue(title["old"]["stageAgreesWithIndependentPredicates"])
        self.assertTrue(title["new"]["stageAgreesWithIndependentPredicates"])

    def test_resolved_color_change_keeps_the_fan_out(self):
        value_case = self.report["valueChange"]
        self.assertEqual(value_case["edit"]["resolvedBefore"], "#62748e")
        self.assertEqual(value_case["edit"]["resolvedAfter"], "#112233")
        self.assertEqual(value_case["edit"]["fromText"], "text-muted-foreground")
        self.assertEqual(value_case["old"]["styleGate"], [FORBIDDEN])
        self.assertEqual(value_case["new"]["styleGate"], [FORBIDDEN])
        self.assertEqual(value_case["old"]["components"], cause.HISTORICAL_COMPONENTS)
        self.assertEqual(value_case["new"]["components"], cause.HISTORICAL_COMPONENTS)
        self.assertEqual(value_case["old"]["screens"], cause.HISTORICAL_SCREENS)
        self.assertEqual(value_case["new"]["screens"], cause.HISTORICAL_SCREENS)
        self.assertEqual(value_case["componentsOnlyInOld"], [])
        self.assertEqual(value_case["screensOnlyInOld"], [])
        self.assertFalse(value_case["extracted"])

    def test_direction_order_is_the_supported_counterexample(self):
        order_case = self.report["order"]
        self.assertEqual(order_case["edit"]["winnerBefore"], "column")
        self.assertEqual(order_case["edit"]["winnerAfter"], "row")
        self.assertEqual(
            [item["value"] for item in order_case["edit"]["before"]],
            ["row", "column"],
        )
        self.assertEqual(
            [item["value"] for item in order_case["edit"]["after"]],
            ["column", "row"],
        )
        self.assertEqual(
            [item["fromText"] for item in order_case["edit"]["before"]],
            ["flex", "flex-col"],
        )
        self.assertEqual(order_case["old"]["components"], cause.HISTORICAL_COMPONENTS)
        self.assertEqual(order_case["new"]["components"], cause.HISTORICAL_COMPONENTS)
        self.assertEqual(order_case["old"]["screens"], cause.HISTORICAL_SCREENS)
        self.assertEqual(order_case["new"]["screens"], cause.HISTORICAL_SCREENS)
        self.assertEqual(order_case["componentsOnlyInOld"], [])
        self.assertEqual(order_case["screensOnlyInOld"], [])
        self.assertNotIn(BUTTON, order_case["orderDiscarded"]["components"])
        self.assertEqual(order_case["orderDiscarded"]["styleGate"], [])
        self.assertFalse(self.report["priority"]["supported"])
        self.assertEqual(self.report["inventory"]["whenCount"], 0)
        self.assertEqual(self.report["inventory"]["importantCount"], 0)
        self.assertEqual(self.report["inventory"]["priorityCount"], 0)
        self.assertFalse(order_case["extracted"])

    def test_frozen_models_keep_provenance(self):
        retained = self.report["provenanceRetained"]
        self.assertTrue(retained["modelsUnchanged"])
        self.assertTrue(retained["witnessAgrees"])
        self.assertEqual(retained["witnessBefore"]["syntax"], "class")
        self.assertIsNotNone(retained["witnessBefore"]["location"])
        self.assertIn("start", retained["witnessBefore"]["location"])
        again = control.provenance_witness(self.frozen["before"])
        self.assertEqual(again, retained["witnessBefore"])
        self.assertEqual(control.model_digest(self.frozen["before"]), retained["beforeDigest"])
        colored, _edit = control.mutate_resolved_color(self.frozen["after"])
        self.assertNotEqual(control.model_digest(colored), control.model_digest(self.frozen["after"]))
        self.assertEqual(control.model_digest(self.frozen["after"]), retained["afterDigest"])
        copy.deepcopy(self.report)


if __name__ == "__main__":
    unittest.main()
