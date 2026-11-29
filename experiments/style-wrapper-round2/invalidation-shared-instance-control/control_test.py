#!/usr/bin/env python3
"""Single-variable memo-key checks. No browser and no timing cohort."""

import unittest

import control


EXTRAS = list(control.EXTRAS)
MUST = ["card-a", "card-b"]
CARDS = ["card-a", "card-b", "card-c"]
SHARED = {"card-a": "pkg#Shared", "card-b": "pkg#Shared", "card-c": "pkg#Other"}


def patch(screens):
    return {
        "invalidationLane": "route",
        "affectedComponents": ["pkg#Shared"],
        "affectedScreens": list(screens),
    }


class SharedInstanceTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.report = control.summarize(control.observe())

    def test_component_key_matches_every_admin_return(self):
        report = self.report
        self.assertEqual(report["rows"], 40)
        self.assertEqual(report["componentAgrees"], 40)
        self.assertEqual(report["wireMatchesEvent"], 40)
        self.assertTrue(all(report["uniform"].values()))
        self.assertEqual(report["returned"], [control.EDITED, *EXTRAS])
        self.assertEqual(report["stale"], EXTRAS)
        self.assertEqual(report["extraShareOneToken"], 40)
        self.assertEqual(report["editedTokenDiffers"], 40)
        self.assertEqual(
            report["renders"],
            [control.FORBIDDEN, *([control.ROUTE_COMPONENT] * 5)],
        )
        self.assertEqual(
            report["sharedComponents"],
            [{"componentId": control.ROUTE_COMPONENT, "instances": EXTRAS}],
        )

    def test_screen_list_matches_route_and_not_neutral(self):
        report = self.report
        self.assertEqual(report["screenAgrees"], {"route": 20, "neutral": 0})
        self.assertEqual(report["routeScreens"], [control.EDITED, *EXTRAS])
        self.assertEqual(report["routeReason"], "route-file-closure")
        self.assertEqual(report["routeComponents"], [control.FORBIDDEN, control.ROUTE_COMPONENT])
        self.assertIn("src/routes/_authenticated/errors/$error.tsx", report["routeFiles"])
        self.assertIn("src/features/errors/forbidden.tsx", report["routeFiles"])
        self.assertEqual(report["neutralReason"], "neutral-fact-and-inherited")
        self.assertEqual(
            report["neutralComponents"],
            [
                "src/components/ui/button.tsx#Button",
                control.FORBIDDEN,
                control.ROUTE_COMPONENT,
            ],
        )
        self.assertGreater(len(report["neutralScreens"]), len(report["returned"]))
        self.assertTrue(set(report["returned"]).issubset(report["neutralScreens"]))
        self.assertFalse(report["buttonIsScreenRoot"])
        self.assertNotIn(control.ROUTE_COMPONENT, report["extraScreenRoots"])
        self.assertNotIn(control.FORBIDDEN, report["extraScreenRoots"])
        self.assertEqual(report["parentAgrees"], 0)
        self.assertEqual(report["editedScreenAgrees"], 0)
        self.assertEqual(report["mounted"], 29)

    def test_two_shared_instances_must_both_update(self):
        both = patch(MUST)
        by_component, tokens = control.refreshed(CARDS, SHARED, both, "component")
        by_screen, _tokens = control.refreshed(CARDS, SHARED, both, "screen")
        self.assertEqual(by_component, MUST)
        self.assertEqual(by_screen, MUST)
        self.assertIs(tokens["card-a"], tokens["card-b"])
        self.assertIsNot(tokens["card-a"], tokens["card-c"])

        named_one = patch(["card-a"])
        only_edited, _tokens = control.refreshed(CARDS, SHARED, named_one, "screen")
        still_both, shared_tokens = control.refreshed(CARDS, SHARED, named_one, "component")
        self.assertEqual(only_edited, ["card-a"])
        self.assertEqual(still_both, MUST)
        self.assertIs(shared_tokens["card-a"], shared_tokens["card-b"])
        self.assertEqual(CARDS, ["card-a", "card-b", "card-c"])


if __name__ == "__main__":
    unittest.main()
