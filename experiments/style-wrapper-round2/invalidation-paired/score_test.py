#!/usr/bin/env python3
"""Scorer gates: renderer calls, keyed pairs, warm timing, unrelated clocks."""

import hashlib
import json
import tempfile
import unittest
from pathlib import Path

import score


ROOT = Path(__file__).resolve().parent
EVIDENCE = ROOT / "evidence"


def sample(
    sample_id,
    index,
    renders,
    changed,
    total=40.0,
    visible=True,
    affected=None,
    first=False,
    model=True,
    within=False,
    time_class=None,
    mounted=None,
    card_renderers=None,
    file=None,
):
    row = {
        "id": sample_id,
        "index": index,
        "first": first or index == 1,
        "visible": visible,
        "totalMs": total,
        "renders": list(renders),
        "uniqueRenders": list(dict.fromkeys(renders)),
        "changedCards": [{"id": card_id, "headingText": "", "headingColor": ""} for card_id in changed],
        "modelAgrees": model,
        "within66": within,
        "invalidation": {"affectedComponents": list(affected if affected is not None else renders), "affectedScreens": [], "reason": "test"},
        "mountedBefore": list(mounted) if mounted is not None else ["/", "/examples.html"],
    }
    if time_class:
        row["timeClass"] = time_class
    if card_renderers is not None:
        row["cardRenderers"] = card_renderers
    if file is not None:
        row["file"] = file
    return row


def write_lanes(root, lanes, population="fixture", base="fixture-base", screen="route:/", bases=None, screens=None, populations=None):
    bases = bases or {}
    screens = screens or {}
    populations = populations or {}
    for name, rows in lanes.items():
        dest = root / name
        dest.mkdir(parents=True)
        (dest / "result.json").write_text(
            json.dumps(
                {
                    "role": "invalidation-paired-run",
                    "population": populations.get(name, population),
                    "baseModelHash": bases.get(name, base),
                    "screen": screens.get(name, screen),
                    "rows": rows,
                }
            )
        )


# Recorded screen route/component pairs. The dialog card does not share a name with its renderer.
SITE_MAP = [
    {"card": "/examples.html", "renderer": "examples.html#document"},
    {"card": "/", "renderer": "index.html#document"},
    {"card": "/architecture.html", "renderer": "architecture.html#document"},
    {"card": "/cli.html", "renderer": "cli.html#document"},
    {"card": "/examples.html#overlay:manifest-dialog", "renderer": "examples.html#dialog-manifest-dialog"},
]
SITE_MOUNTED = [item["card"] for item in SITE_MAP]
SITE_RENDERERS = [item["renderer"] for item in SITE_MAP]
SITE_CHANGED = ["/", "/examples.html", "/architecture.html", "/cli.html"]
SITE_CHANGED_RENDERERS = [
    "index.html#document",
    "examples.html#document",
    "architecture.html#document",
    "cli.html#document",
]


class ScoreTests(unittest.TestCase):
    def test_repeated_extra_and_missing_renders_forbid_the_claim(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            full = [
                sample("edit", 2, ["card-a"], ["/"], total=50),
            ]
            route = [
                sample("edit", 2, ["card-a", "card-a"], ["/"], total=30, affected=["card-a"]),
            ]
            neutral_missing = [
                sample("edit", 2, ["card-a"], ["/"], total=30, affected=["card-a", "card-b"]),
            ]
            write_lanes(
                root,
                {
                    "full": [{"width": 1440, "samples": full}],
                    "route": [{"width": 1440, "samples": route}],
                    "neutral": [{"width": 1440, "samples": neutral_missing}],
                },
            )
            report = score.score(root)
            by_lane = {pair["lane"]: pair for pair in report["pairs"]}
            self.assertEqual(by_lane["route"]["repeatedRenders"], ["card-a"])
            self.assertEqual(by_lane["route"]["extraRenders"], ["card-a"])
            self.assertFalse(by_lane["route"]["speedClaimAllowed"])
            self.assertEqual(by_lane["neutral"]["missingRenders"], ["card-b"])
            self.assertFalse(by_lane["neutral"]["speedClaimAllowed"])

    def test_exact_calls_allow_a_claim_when_changed_ids_match(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            rows = [{"width": 390, "samples": [sample("edit", 2, ["card-b", "card-a"], ["route:/"], total=20, within=True)]}]
            write_lanes(root, {"full": rows, "route": rows, "neutral": rows})
            report = score.score(root)
            self.assertTrue(all(pair["speedClaimAllowed"] is False for pair in report["pairs"]))
            self.assertTrue(all(pair["speedClaimReason"] == "unknown-mapping" for pair in report["pairs"]))
            self.assertEqual(report["pairs"][0]["missingRenders"], [])
            self.assertEqual(report["pairs"][0]["repeatedRenders"], [])

    def test_mapped_selective_calls_allow_a_claim(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            full = sample(
                "edit",
                2,
                list(SITE_RENDERERS),
                list(SITE_CHANGED),
                total=50,
                mounted=SITE_MOUNTED,
                card_renderers=SITE_MAP,
                file="style.css",
            )
            lane = sample(
                "edit",
                2,
                list(SITE_CHANGED_RENDERERS),
                list(SITE_CHANGED),
                total=20,
                within=True,
                affected=list(SITE_RENDERERS),
                mounted=SITE_MOUNTED,
                card_renderers=SITE_MAP,
                file="style.css",
            )
            write_lanes(
                root,
                {
                    "full": [{"width": 390, "samples": [full]}],
                    "route": [{"width": 390, "samples": [lane]}],
                    "neutral": [{"width": 390, "samples": [lane]}],
                },
            )
            report = score.score(root)
            self.assertTrue(all(pair["speedClaimAllowed"] for pair in report["pairs"]))
            self.assertEqual(report["pairs"][0]["speedClaimReason"], "ok")
            self.assertEqual(report["pairs"][0]["missingRenders"], ["examples.html#dialog-manifest-dialog"])
            self.assertEqual(report["pairs"][0]["selectiveMissing"], [])
            self.assertEqual(report["pairs"][0]["selectiveExtra"], [])
            self.assertEqual(sorted(report["pairs"][0]["expectedRenderers"]), sorted(SITE_CHANGED_RENDERERS))

    def test_both_lanes_agreeing_on_over_invalidation_is_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            full = sample(
                "inherited-style",
                2,
                list(SITE_RENDERERS),
                list(SITE_CHANGED),
                total=106,
                mounted=SITE_MOUNTED,
                card_renderers=SITE_MAP,
                file="style.css",
            )
            broad = sample(
                "inherited-style",
                2,
                list(SITE_RENDERERS),
                list(SITE_CHANGED),
                total=98,
                affected=list(SITE_RENDERERS),
                mounted=SITE_MOUNTED,
                card_renderers=SITE_MAP,
                file="style.css",
            )
            write_lanes(
                root,
                {
                    "full": [{"width": 1440, "samples": [full]}],
                    "route": [{"width": 1440, "samples": [broad]}],
                    "neutral": [{"width": 1440, "samples": [broad]}],
                },
            )
            report = score.score(root)
            self.assertEqual(len(report["pairs"]), 2)
            for pair in report["pairs"]:
                self.assertEqual(pair["missingRenders"], [])
                self.assertEqual(pair["extraRenders"], [])
                self.assertEqual(pair["repeatedRenders"], [])
                self.assertEqual(pair["staleCards"], [])
                self.assertEqual(pair["extraCards"], [])
                self.assertEqual(pair["selectiveExtra"], ["examples.html#dialog-manifest-dialog"])
                self.assertFalse(pair["speedClaimAllowed"])
                self.assertEqual(pair["speedClaimReason"], "selective-render")
                self.assertTrue(pair["fullModelAgrees"])
                self.assertTrue(pair["mappingKnown"])

    def test_parallel_arrays_and_names_are_not_a_mapping(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            # mountedBefore[i] lines up with renders[i]. A zip would name every changed card.
            aligned = sample(
                "inherited-style",
                2,
                list(SITE_RENDERERS),
                list(SITE_MOUNTED),
                mounted=SITE_MOUNTED,
                file="style.css",
            )
            write_lanes(
                root,
                {
                    "full": [{"width": 1440, "samples": [aligned]}],
                    "route": [{"width": 1440, "samples": [aligned]}],
                },
            )
            zipped = score.score(root)["pairs"][0]
            self.assertFalse(zipped["speedClaimAllowed"])
            self.assertEqual(zipped["speedClaimReason"], "unknown-mapping")
            self.assertIsNone(zipped["expectedRenderers"])
            self.assertFalse(zipped["mappingKnown"])
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            # "/" beside index.html#document is still not a recorded screen pair.
            named = sample(
                "edit",
                2,
                ["index.html#document"],
                ["/"],
                mounted=["/"],
                file="index.html",
            )
            write_lanes(root, {"full": [{"width": 1440, "samples": [named]}], "route": [{"width": 1440, "samples": [named]}]})
            guessed = score.score(root)["pairs"][0]
            self.assertFalse(guessed["speedClaimAllowed"])
            self.assertEqual(guessed["speedClaimReason"], "unknown-mapping")

    def test_full_control_model_base_workload_and_once_each(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            common = dict(mounted=SITE_MOUNTED, card_renderers=SITE_MAP, file="style.css")
            full = sample("edit", 2, list(SITE_RENDERERS), list(SITE_CHANGED), total=50, model=False, **common)
            lane = sample("edit", 2, list(SITE_CHANGED_RENDERERS), list(SITE_CHANGED), total=20, **common)
            write_lanes(root, {"full": [{"width": 1440, "samples": [full]}], "route": [{"width": 1440, "samples": [lane]}]})
            self.assertEqual(score.score(root)["pairs"][0]["speedClaimReason"], "full-model")
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            common = dict(mounted=SITE_MOUNTED, card_renderers=SITE_MAP, file="style.css")
            full = sample("edit", 2, list(SITE_RENDERERS), list(SITE_CHANGED), total=50, **common)
            lane = sample("edit", 2, list(SITE_CHANGED_RENDERERS), list(SITE_CHANGED), total=20, **common)
            write_lanes(
                root,
                {"full": [{"width": 1440, "samples": [full]}], "route": [{"width": 1440, "samples": [lane]}]},
                bases={"route": "other-base"},
            )
            self.assertEqual(score.score(root)["pairs"][0]["speedClaimReason"], "base-model")
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            common = dict(mounted=SITE_MOUNTED, card_renderers=SITE_MAP)
            full = sample("edit", 2, list(SITE_RENDERERS), list(SITE_CHANGED), total=50, file="style.css", **common)
            lane = sample("edit", 2, list(SITE_CHANGED_RENDERERS), list(SITE_CHANGED), total=20, file="index.html", **common)
            write_lanes(root, {"full": [{"width": 1440, "samples": [full]}], "route": [{"width": 1440, "samples": [lane]}]})
            self.assertEqual(score.score(root)["pairs"][0]["speedClaimReason"], "workload")
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            common = dict(mounted=SITE_MOUNTED, card_renderers=SITE_MAP, file="style.css")
            repeated = list(SITE_RENDERERS) + ["index.html#document"]
            full = sample("edit", 2, repeated, list(SITE_CHANGED), total=50, **common)
            lane = sample("edit", 2, list(SITE_CHANGED_RENDERERS), list(SITE_CHANGED), total=20, **common)
            write_lanes(root, {"full": [{"width": 1440, "samples": [full]}], "route": [{"width": 1440, "samples": [lane]}]})
            denied = score.score(root)["pairs"][0]
            self.assertEqual(denied["speedClaimReason"], "full-render")
            self.assertFalse(denied["speedClaimAllowed"])
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            shared = [
                {"card": "/", "renderer": "same-renderer"},
                {"card": "/other", "renderer": "same-renderer"},
            ]
            full = sample("edit", 2, ["same-renderer"], ["/", "/other"], total=50, mounted=["/", "/other"], card_renderers=shared, file="style.css")
            lane = sample("edit", 2, ["same-renderer"], ["/", "/other"], total=20, mounted=["/", "/other"], card_renderers=shared, file="style.css")
            write_lanes(root, {"full": [{"width": 1440, "samples": [full]}], "route": [{"width": 1440, "samples": [lane]}]})
            self.assertEqual(score.score(root)["pairs"][0]["speedClaimReason"], "renderer-not-distinct")

    def test_pairs_by_workload_width_id_index_not_zip_order(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            mapping = [
                {"card": "/", "renderer": "render-root"},
                {"card": "/other", "renderer": "render-other"},
            ]
            mounted = ["/", "/other"]
            full_renders = ["render-other", "render-root"]
            full_samples = [
                sample("second", 2, full_renders, ["/other"], total=40, mounted=mounted, card_renderers=mapping, file="index.html"),
                sample("first", 1, full_renders, ["/"], total=80, first=True, mounted=mounted, card_renderers=mapping, file="index.html"),
            ]
            route_samples = [
                sample("first", 1, ["render-root"], ["/"], total=70, first=True, mounted=mounted, card_renderers=mapping, file="index.html"),
                sample("second", 2, ["render-other"], ["/other"], total=30, mounted=mounted, card_renderers=mapping, file="index.html"),
            ]
            write_lanes(
                root,
                {
                    "full": [{"width": 1440, "samples": full_samples}],
                    "route": [{"width": 1440, "samples": route_samples}],
                },
            )
            report = score.score(root)
            paired = {(pair["id"], pair["index"]): pair for pair in report["pairs"]}
            self.assertEqual(paired[("first", 1)]["changedIds"], ["/"])
            self.assertEqual(paired[("first", 1)]["fullChangedIds"], ["/"])
            self.assertEqual(paired[("first", 1)]["staleCards"], [])
            self.assertEqual(paired[("second", 2)]["fullMs"], 40)
            self.assertEqual(paired[("second", 2)]["laneMs"], 30)
            self.assertTrue(paired[("second", 2)]["speedClaimAllowed"])
            self.assertTrue(paired[("first", 1)]["speedClaimAllowed"])
            group = report["lanes"]["full"]["groups"][0]
            self.assertEqual(group["firstMs"], 80)
            self.assertEqual(group["warmMedianMs"], 40)
            self.assertNotIn(80, [group["warmMedianMs"], group["warmP95Ms"]])

    def test_missing_partner_is_not_zipped_onto_a_neighbor(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write_lanes(
                root,
                {
                    "full": [{"width": 1440, "samples": [sample("only-full", 2, ["card-a"], ["/"], total=40)]}],
                    "route": [{"width": 1440, "samples": [sample("only-route", 2, ["card-a"], ["/"], total=20)]}],
                },
            )
            report = score.score(root)
            self.assertEqual(len(report["pairs"]), 1)
            pair = report["pairs"][0]
            self.assertEqual(pair["id"], "only-route")
            self.assertIsNone(pair["fullChangedIds"])
            self.assertFalse(pair["pairComplete"])
            self.assertFalse(pair["speedClaimAllowed"])
            listed = {(row["id"], tuple(row["lanes"])) for row in report["changedIds"]}
            self.assertIn(("only-full", ("full",)), {(row["id"], tuple(row["lanes"])) for row in report["changedIds"]})
            self.assertIn("route", report["changedIds"][1]["lanes"] if report["changedIds"][1]["id"] == "only-route" else report["changedIds"][0]["lanes"])
            self.assertTrue(listed)

    def test_warm_median_excludes_first_misses_and_incomplete_samples(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            broken = sample("02", 2, ["card-a"], ["/"], total=9999)
            del broken["renders"]
            samples = [
                sample("01", 1, ["card-a"], ["/"], total=1000, first=True),
                sample("02", 2, ["card-a"], ["/"], total=10),
                sample("03", 3, ["card-a"], ["/"], total=30),
                sample("04", 4, ["card-a"], ["/"], total=None, visible=False),
                broken,
            ]
            write_lanes(root, {"full": [{"width": 1440, "samples": samples}]})
            report = score.score(root)
            group = report["lanes"]["full"]["groups"][0]
            self.assertEqual(group["firstMs"], 1000)
            self.assertEqual(group["firstTimeClass"], "measured")
            self.assertFalse(group["firstIsP95"])
            self.assertEqual(group["warmMedianMs"], 20)
            self.assertEqual(group["warmP95Ms"], 30)
            self.assertEqual(group["warmN"], 2)
            self.assertEqual(group["rejectedIncomplete"], 1)
            self.assertTrue(group["p95ExcludesFirst"])
            self.assertTrue(group["p95ExcludesMisses"])

    def test_unrelated_without_observation_is_unmeasured_and_keeps_null_time(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            unrelated = sample("unrelated", 4, ["examples.html#document"], ["/examples.html"], total=None, visible=False)
            unrelated["mountedBefore"] = ["/", "/examples.html"]
            full = sample("unrelated", 4, ["examples.html#document"], ["/examples.html"], total=None, visible=False)
            full["mountedBefore"] = ["/", "/examples.html"]
            write_lanes(
                root,
                {
                    "full": [{"width": 1440, "samples": [full]}],
                    "route": [{"width": 1440, "samples": [unrelated]}],
                },
            )
            report = score.score(root)
            pair = report["pairs"][0]
            self.assertEqual(pair["timeClass"], "unmeasured")
            self.assertIsNone(pair["laneMs"])
            self.assertIsNone(pair["recordedMs"])
            self.assertTrue(pair["observation"]["targetChanged"])
            self.assertTrue(pair["observation"]["homeStable"])
            self.assertEqual(pair["observation"]["source"], "changed-cards")
            self.assertFalse(pair["speedClaimAllowed"])
            self.assertEqual(pair["transition"], "unmeasured")

    def test_stored_evidence_rows_are_not_rewritten(self):
        hashes = {}
        for path in EVIDENCE.glob("*/*/result.json"):
            hashes[path] = hashlib.sha256(path.read_bytes()).hexdigest()
        text = score.score(EVIDENCE / "text")
        style = score.score(EVIDENCE / "style")
        for path, digest in hashes.items():
            self.assertEqual(hashlib.sha256(path.read_bytes()).hexdigest(), digest)
        text_1440 = next(group for group in text["lanes"]["full"]["groups"] if group["width"] == 1440)
        self.assertEqual(text_1440["firstMs"], 853.898681640625)
        self.assertNotEqual(text_1440["warmP95Ms"], text_1440["firstMs"])
        self.assertGreater(text_1440["warmN"], 0)
        self.assertTrue(all(pair["speedClaimAllowed"] is False for pair in text["pairs"] + style["pairs"]))
        inherited = [pair for pair in style["pairs"] if pair["id"] == "inherited-style" and pair["timeClass"] == "measured"]
        self.assertGreaterEqual(len(inherited), 4)
        self.assertTrue(all(pair["missingRenders"] == [] and pair["extraRenders"] == [] and pair["repeatedRenders"] == [] for pair in inherited))
        self.assertTrue(all(pair["speedClaimReason"] == "unknown-mapping" and pair["mappingKnown"] is False for pair in inherited))
        self.assertTrue(all(len(pair["fullChangedIds"]) == 4 and len(pair["uniqueRenders"]) == 5 for pair in inherited))
        unrelated = [pair for pair in style["pairs"] if pair["id"] == "unrelated"]
        self.assertTrue(unrelated)
        self.assertTrue(all(pair["timeClass"] == "unmeasured" and pair["laneMs"] is None and pair["recordedMs"] is None for pair in unrelated))
        self.assertTrue(all(pair["speedClaimAllowed"] is False for pair in unrelated))
        local = [pair for pair in style["pairs"] if pair["id"] == "local-style"]
        self.assertTrue(all(pair["timeClass"] == "unmeasured" and pair["laneMs"] is None for pair in local))


if __name__ == "__main__":
    unittest.main()
