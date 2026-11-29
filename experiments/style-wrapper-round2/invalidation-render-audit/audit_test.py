#!/usr/bin/env python3
"""Fail-closed gates for the redraw audit. Maps come from exact id and route strings."""

import json
import tempfile
import unittest
from pathlib import Path

import audit


SHA = "a" * 64
OTHER_SHA = "b" * 64


def sample(index, renders, changed, mounted, model=True, total=40.0, within=False, affected=None):
    return {
        "id": f"{index:02d}",
        "index": index,
        "first": index == 1,
        "visible": total is not None,
        "totalMs": total,
        "within66": within,
        "modelAgrees": model,
        "renders": list(renders),
        "changedCards": [{"id": card} for card in changed],
        "mountedBefore": list(mounted),
        "invalidation": {"affectedComponents": list(affected if affected is not None else renders)},
    }


def document(workload, rows, sha=SHA, size=10, agrees=True, base="base-model", include_archive=True):
    body = {
        "role": "invalidation-workloads-run",
        "workload": workload,
        "population": "historical-text",
        "screen": "route:/",
        "baseModelHash": base,
        "baseModelBytes": size,
        "rows": rows,
    }
    if include_archive:
        body["archiveSha256"] = sha
        body["baseFileSha256"] = sha
        body["archiveShaAgrees"] = agrees
    return body


def write_cohort(root, workload, lanes, **document_kwargs):
    root = Path(root)
    for name, rows in lanes.items():
        dest = root / name
        dest.mkdir(parents=True)
        (dest / "result.json").write_text(json.dumps(document(workload, rows, **document_kwargs)))


def write_map(path, screens, sha=SHA, size=10, role="archive-screen-map"):
    Path(path).write_text(
        json.dumps(
            {
                "role": role,
                "maps": [{"archiveSha256": sha, "bytes": size, "screens": screens}],
            }
        )
    )


def run(root, mapping, workload="fixture", manifest=None):
    return audit.audit([(workload, root)], mapping, manifest)


HOME = {"id": "route:/", "name": "Home", "route": "card-home", "component": "root-home"}
OTHER = {"id": "route:/other", "name": "Other", "route": "card-other", "component": "root-other"}
MOUNTED = ["card-other", "card-home"]
CHANGED = ["card-home"]


def positive_lanes():
    full = [sample(1, ["root-other", "root-home"], CHANGED, MOUNTED, total=100.0)]
    selective = [sample(1, ["root-home"], CHANGED, MOUNTED, total=10.0, within=True, affected=["not-a-root"])]
    return {
        "full": [{"width": 1440, "samples": full}],
        "route": [{"width": 1440, "samples": selective}],
        "neutral": [{"width": 1440, "samples": selective}],
    }


class AuditTests(unittest.TestCase):
    def test_exact_route_component_map_allows_a_memo_claim_only(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write_cohort(root / "fixture", "fixture", positive_lanes())
            mapping = root / "archive-screens.json"
            write_map(mapping, [HOME, OTHER])
            report = run(root / "fixture", mapping)
            pair = report["pairs"][0]
            self.assertTrue(pair["memoClaimAllowed"])
            self.assertFalse(pair["actualRendererClaimAllowed"])
            self.assertEqual(pair["actual"]["reason"], "no-actual-call-instrumentation")
            self.assertEqual(pair["actual"]["calls"], None)
            self.assertEqual(pair["expectedRoots"], ["root-home"])
            self.assertNotIn("totalMs", pair)
            self.assertFalse(report["checklist"]["closed"])
            self.assertEqual(report["clocks"]["byWorkload"]["fixture"]["route"]["1440"]["coldMs"], 10.0)
            self.assertTrue(report["clocks"]["byLane"]["route"]["coldWithin66"])

    def test_exact_identifiers_map_and_prefixes_are_not_invented(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            mapping = root / "archive-screens.json"
            write_map(mapping, [HOME, OTHER])

            by_id = positive_lanes()
            for name, rows in by_id.items():
                sample_row = rows[0]["samples"][0]
                sample_row["mountedBefore"] = ["route:/", "route:/other"]
                sample_row["changedCards"] = [{"id": "route:/"}]
                sample_row["renders"] = ["root-other", "root-home"] if name == "full" else ["root-home"]
            write_cohort(root / "by-id", "fixture", by_id)
            identified = next(item for item in run(root / "by-id", mapping)["pairs"] if item["lane"] == "route")
            self.assertTrue(identified["memoClaimAllowed"])
            self.assertEqual(identified["expectedRoots"], ["root-home"])
            self.assertFalse(identified["actualRendererClaimAllowed"])

            prefixed = positive_lanes()
            for rows in prefixed.values():
                sample_row = rows[0]["samples"][0]
                sample_row["mountedBefore"] = ["route:card-home", "route:card-other"]
                sample_row["changedCards"] = [{"id": "route:card-home"}]
                sample_row["renders"] = ["root-home"]
            write_cohort(root / "prefixed", "fixture", prefixed)
            invented = next(item for item in run(root / "prefixed", mapping)["pairs"] if item["lane"] == "route")
            self.assertIn("missing-mapping", invented["reasons"])
            self.assertIsNone(invented["expectedRoots"])
            self.assertFalse(invented["memoClaimAllowed"])

            named = positive_lanes()
            for rows in named.values():
                sample_row = rows[0]["samples"][0]
                sample_row["mountedBefore"] = ["Home", "Other"]
                sample_row["changedCards"] = [{"id": "Home"}]
            write_cohort(root / "named", "fixture", named)
            display = next(item for item in run(root / "named", mapping)["pairs"] if item["lane"] == "route")
            self.assertIn("missing-mapping", display["reasons"])
            self.assertIsNone(display["expectedRoots"])

    def test_parallel_arrays_duplicate_roots_and_byte_mismatch_fail_closed(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write_cohort(root / "fixture", "fixture", positive_lanes())
            zipped = root / "zipped.json"
            zipped.write_text(
                json.dumps(
                    {
                        "role": "archive-screen-map",
                        "maps": [
                            {
                                "archiveSha256": SHA,
                                "bytes": 10,
                                "cards": ["card-home", "card-other"],
                                "renderers": ["root-home", "root-other"],
                            }
                        ],
                    }
                )
            )
            zipped_report = run(root / "fixture", zipped)
            self.assertFalse(zipped_report["pairs"][0]["memoClaimAllowed"])
            self.assertIn("ambiguous-mapping", zipped_report["pairs"][0]["reasons"])

            conflicted = root / "conflict.json"
            write_map(
                conflicted,
                [HOME, {"route": "card-home", "component": "root-second"}],
            )
            self.assertIn("ambiguous-mapping", run(root / "fixture", conflicted)["pairs"][0]["reasons"])

            shared = root / "shared.json"
            write_map(shared, [HOME, {"route": "card-other", "component": "root-home"}])
            shared_reasons = run(root / "fixture", shared)["pairs"][0]["reasons"]
            self.assertIn("duplicate-root", shared_reasons)
            self.assertIsNone(run(root / "fixture", shared)["pairs"][0]["expectedRoots"])

            unused = root / "unused-share.json"
            write_map(unused, [HOME, OTHER, {"id": "route:/spare", "route": "card-spare", "component": "root-home"}])
            unused_pair = run(root / "fixture", unused)["pairs"][0]
            self.assertTrue(unused_pair["memoClaimAllowed"])
            self.assertNotIn("duplicate-root", unused_pair["reasons"])

            wrong_size = root / "size.json"
            write_map(wrong_size, [HOME, OTHER], size=11)
            self.assertIn("archive-bytes", run(root / "fixture", wrong_size)["pairs"][0]["reasons"])

            wrong_sha = root / "sha.json"
            write_map(wrong_sha, [HOME, OTHER], sha=OTHER_SHA)
            self.assertIn("missing-mapping", run(root / "fixture", wrong_sha)["pairs"][0]["reasons"])

            upper = root / "upper.json"
            write_map(upper, [HOME, OTHER], sha=SHA.upper())
            self.assertIn("missing-mapping", run(root / "fixture", upper)["pairs"][0]["reasons"])

    def test_call_faults_model_disagreement_and_unproven_full_control(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            mapping = root / "archive-screens.json"
            write_map(mapping, [HOME, OTHER])

            extra = positive_lanes()
            extra["route"][0]["samples"][0]["renders"] = ["root-home", "root-other"]
            write_cohort(root / "extra", "fixture", extra)
            extra_pair = next(item for item in run(root / "extra", mapping)["pairs"] if item["lane"] == "route")
            self.assertEqual(extra_pair["reasons"], ["extra-memo-evaluations"])
            self.assertNotIn("unproven-full-control", extra_pair["reasons"])

            missing_full = positive_lanes()
            missing_full["full"][0]["samples"][0]["renders"] = ["root-home"]
            write_cohort(root / "full-miss", "fixture", missing_full)
            full_miss = next(item for item in run(root / "full-miss", mapping)["pairs"] if item["lane"] == "route")
            self.assertIn("unproven-full-control", full_miss["reasons"])
            self.assertIn("missing-memo-evaluations", full_miss["reasons"])
            self.assertFalse(full_miss["memoClaimAllowed"])
            self.assertEqual(full_miss["memo"]["lane"]["missing"], [])

            doubled = positive_lanes()
            doubled["full"][0]["samples"][0]["renders"] = ["root-home", "root-home", "root-other"]
            write_cohort(root / "doubled", "fixture", doubled)
            doubled_pair = next(item for item in run(root / "doubled", mapping)["pairs"] if item["lane"] == "route")
            self.assertIn("duplicate-memo-evaluations", doubled_pair["reasons"])
            self.assertIn("unproven-full-control", doubled_pair["reasons"])
            self.assertEqual(doubled_pair["memo"]["lane"]["repeated"], [])

            disagreed = positive_lanes()
            disagreed["route"][0]["samples"][0]["modelAgrees"] = False
            write_cohort(root / "lane-model", "fixture", disagreed)
            lane_model = next(item for item in run(root / "lane-model", mapping)["pairs"] if item["lane"] == "route")
            self.assertEqual(lane_model["reasons"], ["model-disagreement"])

            full_model = positive_lanes()
            full_model["full"][0]["samples"][0]["modelAgrees"] = False
            write_cohort(root / "full-model", "fixture", full_model)
            full_disagreement = next(item for item in run(root / "full-model", mapping)["pairs"] if item["lane"] == "neutral")
            self.assertIn("model-disagreement", full_disagreement["reasons"])
            self.assertIn("unproven-full-control", full_disagreement["reasons"])
            self.assertFalse(full_disagreement["actualRendererClaimAllowed"])

    def test_identity_pairing_does_not_zip_by_position_or_population(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            mapping = root / "archive-screens.json"
            write_map(mapping, [HOME, OTHER])
            lanes = {
                "full": [{"width": 1440, "samples": [sample(1, ["root-home", "root-other"], CHANGED, MOUNTED)]}],
                "route": [{"width": 1440, "samples": [sample(2, ["root-home"], CHANGED, MOUNTED)]}],
                "neutral": [{"width": 1440, "samples": [sample(2, ["root-home"], CHANGED, MOUNTED)]}],
            }
            write_cohort(root / "shifted", "fixture", lanes)
            report = run(root / "shifted", mapping)
            self.assertTrue(all("unpaired" in pair["reasons"] for pair in report["pairs"]))
            self.assertFalse(any(pair["memoClaimAllowed"] for pair in report["pairs"]))
            self.assertEqual(report["completeIdentities"], 0)

            write_cohort(root / "one", "one", positive_lanes(), base="one-base")
            write_cohort(root / "two", "two", positive_lanes(), base="two-base")
            separate = audit.audit([("one", root / "one"), ("two", root / "two")], mapping)
            self.assertEqual(separate["completeIdentities"], 2)
            self.assertEqual({pair["workload"] for pair in separate["pairs"]}, {"one", "two"})

            duplicated = positive_lanes()
            duplicated["full"][0]["samples"].append(sample(1, ["root-home"], CHANGED, MOUNTED))
            write_cohort(root / "dup", "fixture", duplicated)
            dup_report = run(root / "dup", mapping)
            self.assertTrue(all("duplicate-identity" in pair["reasons"] for pair in dup_report["pairs"]))
            self.assertEqual(dup_report["completeIdentities"], 0)

    def test_absent_mapping_still_separates_clocks(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            lanes = positive_lanes()
            warm = [
                sample(1, ["root-home", "root-other"], CHANGED, MOUNTED, total=100.0),
                sample(2, ["root-home", "root-other"], CHANGED, MOUNTED, total=10.0, within=True),
                sample(3, ["root-home", "root-other"], CHANGED, MOUNTED, total=30.0),
                sample(4, ["root-home", "root-other"], CHANGED, MOUNTED, total=20.0),
            ]
            lanes["full"][0]["samples"] = warm
            lanes["route"][0]["samples"] = warm
            lanes["neutral"][0]["samples"] = warm
            write_cohort(root / "fixture", "fixture", lanes)
            missing = root / "missing" / "archive-screens.json"
            report = run(root / "fixture", missing)
            self.assertFalse(report["mapping"]["present"])
            self.assertEqual(report["mapping"]["status"], "absent")
            self.assertTrue(all("missing-mapping" in pair["reasons"] for pair in report["pairs"]))
            self.assertTrue(all(pair["actualRendererClaimAllowed"] is False for pair in report["pairs"]))
            clock = report["clocks"]["byLane"]["full"]
            self.assertEqual(clock["coldMs"], 100.0)
            self.assertEqual(clock["warmMedianMs"], 20.0)
            self.assertEqual(clock["warmP95Ms"], 30.0)
            self.assertEqual(clock["warmWithin66"], 1)
            self.assertEqual(clock["allWithin66"], 1)
            self.assertNotIn("warmValues", clock)

    def test_route_string_workload_id_and_hash_kind_are_not_rewritten(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            lanes = positive_lanes()
            for rows in lanes.values():
                sample_row = rows[0]["samples"][0]
                sample_row["mountedBefore"] = ["route:/", "route:/other"]
                sample_row["changedCards"] = [{"id": "route:/"}]
                sample_row["renders"] = ["astro:/", "astro:/other"] if rows is lanes["full"] else ["astro:/"]
            write_cohort(root / "fixture", "fixture", lanes, base="stripped-hash")
            mapping = root / "route-component-map.json"
            mapping.write_text(
                json.dumps(
                    {
                        "role": "frozen-route-component-map",
                        "workloads": [
                            {
                                "id": "someone-else",
                                "archiveSha256": SHA,
                                "bytes": 10,
                                "archiveAgrees": True,
                                "canonicalHash": "no-strip-hash",
                                "canonicalAgrees": False,
                                "strippedCanonicalHash": "stripped-hash",
                                "strippedCanonicalAgrees": True,
                                "pairs": [
                                    {"route": "/", "component": "astro:/"},
                                    {"route": "/other", "component": "astro:/other"},
                                ],
                            }
                        ],
                    }
                )
            )
            report = run(root / "fixture", mapping)
            pair = next(item for item in report["pairs"] if item["lane"] == "route")
            self.assertIn("missing-mapping", pair["reasons"])
            self.assertIsNone(pair["expectedRoots"])
            self.assertFalse(pair["memoClaimAllowed"])
            self.assertNotIn("map-base-mismatch", pair["reasons"])

            wrong_name = root / "wrong-sha.json"
            wrong_name.write_text(
                json.dumps(
                    {
                        "role": "frozen-route-component-map",
                        "workloads": [
                            {
                                "id": "fixture",
                                "archiveSha256": OTHER_SHA,
                                "bytes": 10,
                                "archiveAgrees": True,
                                "pairs": [{"route": "card-home", "component": "root-home"}, {"route": "card-other", "component": "root-other"}],
                            }
                        ],
                    }
                )
            )
            named = run(root / "fixture", wrong_name)
            self.assertIn("missing-mapping", named["pairs"][0]["reasons"])

            mismatch = root / "mismatch.json"
            mismatch.write_text(
                json.dumps(
                    {
                        "role": "frozen-route-component-map",
                        "workloads": [
                            {
                                "id": "fixture",
                                "archiveSha256": SHA,
                                "bytes": 10,
                                "archiveAgrees": True,
                                "strippedCanonicalHash": "other-model",
                                "strippedCanonicalAgrees": False,
                                "pairs": [{"route": "card-home", "component": "root-home"}, {"route": "card-other", "component": "root-other"}],
                            }
                        ],
                    }
                )
            )
            self.assertIn("map-base-mismatch", run(root / "fixture", mismatch)["pairs"][0]["reasons"])

    def test_aliases_are_not_cross_row_collisions(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            home = {"id": "route:/", "route": "/", "component": "root-home"}
            other = {"id": "route:/other", "route": "/other", "component": "root-other"}
            mapping = root / "aliases.json"
            mapping.write_text(
                json.dumps(
                    {
                        "role": "frozen-route-component-map",
                        "workloads": [
                            {
                                "archiveSha256": SHA,
                                "bytes": 10,
                                "archiveAgrees": True,
                                "pairs": [home, other],
                            }
                        ],
                    }
                )
            )
            both = {
                "full": [
                    {
                        "width": 1440,
                        "samples": [sample(1, ["root-other", "root-home"], ["/"], ["/", "/other"])],
                    },
                    {
                        "width": 390,
                        "samples": [sample(1, ["root-home", "root-other"], ["route:/"], ["route:/", "route:/other"])],
                    },
                ],
                "route": [
                    {
                        "width": 1440,
                        "samples": [sample(1, ["root-home"], ["/"], ["/", "/other"], within=True)],
                    },
                    {
                        "width": 390,
                        "samples": [sample(1, ["root-home"], ["route:/"], ["route:/", "route:/other"], within=True)],
                    },
                ],
                "neutral": [
                    {
                        "width": 1440,
                        "samples": [sample(1, ["root-home"], ["/"], ["/", "/other"], within=True)],
                    },
                    {
                        "width": 390,
                        "samples": [sample(1, ["root-home"], ["route:/"], ["route:/", "route:/other"], within=True)],
                    },
                ],
            }
            write_cohort(root / "split", "fixture", both)
            split = run(root / "split", mapping)
            self.assertEqual(split["claims"]["memoEvaluation"]["allowed"], 4)
            self.assertTrue(all(pair["expectedRoots"] == ["root-home"] for pair in split["pairs"]))
            self.assertTrue(all("duplicate-root" not in pair["reasons"] for pair in split["pairs"]))

            aliased = positive_lanes()
            for name, rows in aliased.items():
                sample_row = rows[0]["samples"][0]
                sample_row["mountedBefore"] = ["route:/", "/", "route:/other"]
                sample_row["changedCards"] = [{"id": "route:/"}, {"id": "/"}]
                sample_row["renders"] = ["root-other", "root-home"] if name == "full" else ["root-home"]
            write_cohort(root / "aliased", "fixture", aliased)
            alias_pair = next(item for item in run(root / "aliased", mapping)["pairs"] if item["lane"] == "route")
            self.assertTrue(alias_pair["memoClaimAllowed"])
            self.assertEqual(alias_pair["expectedRoots"], ["root-home"])
            self.assertNotIn("duplicate-root", alias_pair["reasons"])

            collided = root / "collided.json"
            collided.write_text(
                json.dumps(
                    {
                        "role": "frozen-route-component-map",
                        "workloads": [
                            {
                                "archiveSha256": SHA,
                                "bytes": 10,
                                "archiveAgrees": True,
                                "pairs": [home, {"id": "route:/other", "route": "route:/", "component": "root-other"}],
                            }
                        ],
                    }
                )
            )
            self.assertIn("ambiguous-mapping", run(root / "split", collided)["pairs"][0]["reasons"])

    def test_pinned_file_sha_verifies_without_archive_sha_agrees(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            manifest = root / "manifest.json"
            manifest.write_text(
                json.dumps(
                    {
                        "role": "h3-invalidation-inputs",
                        "projects": [
                            {"id": "not-a-join-key", "archiveSha256": SHA, "archiveBytes": 10},
                            {"id": "fixture", "archiveSha256": OTHER_SHA, "archiveBytes": 99},
                        ],
                    }
                )
            )
            lanes = positive_lanes()
            write_cohort(root / "legacy", "fixture", lanes, include_archive=False, base="canon-hash")

            def frozen(path, entry):
                Path(path).write_text(json.dumps({"role": "frozen-route-component-map", "workloads": [entry]}))

            verified = {
                "id": "someone-else",
                "archiveSha256": SHA,
                "fileSha256": SHA,
                "bytes": 10,
                "identicalCopies": True,
                "hashKind": "paired-canonical-no-strip",
                "canonicalHash": "canon-hash",
                "canonicalAgrees": True,
                "archiveAgrees": None,
                "pairs": [HOME, OTHER],
            }
            frozen(root / "verified.json", verified)
            report = run(root / "legacy", root / "verified.json", manifest=manifest)
            pair = next(item for item in report["pairs"] if item["lane"] == "route")
            self.assertTrue(pair["memoClaimAllowed"])
            self.assertTrue(pair["archiveVerified"])
            self.assertEqual(pair["archiveSha256"], SHA)
            self.assertEqual(pair["archiveProvenance"], "manifest-file-sha-no-strip")
            self.assertEqual(pair["expectedRoots"], ["root-home"])
            self.assertFalse(pair["actualRendererClaimAllowed"])

            named = dict(verified)
            named["id"] = "fixture"
            named["archiveSha256"] = "c" * 64
            named["fileSha256"] = "c" * 64
            frozen(root / "named.json", named)
            named_pair = run(root / "legacy", root / "named.json", manifest=manifest)["pairs"][0]
            self.assertIn("unverified-archive", named_pair["reasons"])
            self.assertFalse(named_pair["archiveVerified"])
            self.assertIsNone(named_pair["expectedRoots"])

            stripped = dict(verified)
            stripped["hashKind"] = "file-archive"
            stripped["canonicalHash"] = "no-strip-other"
            stripped["canonicalAgrees"] = False
            stripped["strippedCanonicalHash"] = "canon-hash"
            stripped["strippedCanonicalAgrees"] = True
            frozen(root / "stripped.json", stripped)
            self.assertIn("unverified-archive", run(root / "legacy", root / "stripped.json", manifest=manifest)["pairs"][0]["reasons"])

            copies = dict(verified)
            copies["identicalCopies"] = False
            frozen(root / "copies.json", copies)
            self.assertFalse(run(root / "legacy", root / "copies.json", manifest=manifest)["pairs"][0]["archiveVerified"])

            wrong_bytes = dict(verified)
            wrong_bytes["bytes"] = 11
            frozen(root / "bytes.json", wrong_bytes)
            self.assertFalse(run(root / "legacy", root / "bytes.json", manifest=manifest)["pairs"][0]["archiveVerified"])

            disagreed = dict(verified)
            disagreed["archiveAgrees"] = False
            frozen(root / "disagreed.json", disagreed)
            self.assertFalse(run(root / "legacy", root / "disagreed.json", manifest=manifest)["pairs"][0]["archiveVerified"])

            write_cohort(root / "split-hash", "fixture", lanes, include_archive=False, base="canon-hash")
            neutral = json.loads((root / "split-hash" / "neutral" / "result.json").read_text())
            neutral["baseModelHash"] = "other-hash"
            (root / "split-hash" / "neutral" / "result.json").write_text(json.dumps(neutral))
            split_lanes = {lane: json.loads((root / "split-hash" / lane / "result.json").read_text()) for lane in audit.LANES}
            self.assertIsNone(audit.provenance_archive(split_lanes, audit.load_mapping(root / "verified.json"), audit.load_manifest_pins(manifest)))
            self.assertFalse(run(root / "split-hash", root / "verified.json", manifest=manifest)["pairs"][0]["archiveVerified"])

            write_cohort(root / "explicit-false", "fixture", lanes, agrees=False, base="canon-hash")
            self.assertFalse(run(root / "explicit-false", root / "verified.json", manifest=manifest)["pairs"][0]["archiveVerified"])

    def test_committed_four_workloads_against_the_supplied_map(self):
        report = audit.audit(audit.COHORTS, audit.DEFAULT_MAPPING)
        self.assertTrue(report["mapping"]["present"])
        self.assertEqual(report["mapping"]["status"], "loaded")
        self.assertEqual(report["mapping"]["path"], "invalidation-paired/evidence/style-cohort-warm/route-component-map.json")
        self.assertEqual(report["archivePin"], {"manifest": "invalidation-inputs/manifest.json", "status": "loaded"})
        self.assertEqual(report["claims"]["memoEvaluation"]["allowed"], 84)
        self.assertEqual(report["claims"]["memoEvaluation"]["withheld"], 76)
        self.assertEqual(report["claims"]["actualRenderer"]["allowed"], 0)
        self.assertEqual(report["claims"]["actualRenderer"]["withheld"], 160)
        self.assertEqual(
            report["claims"]["memoEvaluation"]["primaryReasonCounts"],
            {"duplicate-memo-evaluations": 36, "duplicate-root": 40},
        )
        self.assertEqual(
            report["claims"]["memoEvaluation"]["reasonCounts"],
            {
                "duplicate-memo-evaluations": 76,
                "duplicate-root": 40,
                "extra-memo-evaluations": 36,
                "model-disagreement": 40,
                "unproven-full-control": 76,
            },
        )
        self.assertEqual(report["completeIdentities"], 80)
        self.assertEqual(report["selectiveComparisons"], 160)
        self.assertFalse(report["checklist"]["closed"])
        self.assertEqual(report["clocks"]["byLane"]["full"]["allN"], 80)
        self.assertEqual(report["clocks"]["byLane"]["full"]["allWithin66"], 12)
        self.assertEqual(report["clocks"]["byLane"]["route"]["allWithin66"], 14)
        self.assertEqual(report["clocks"]["byLane"]["neutral"]["allWithin66"], 15)
        self.assertEqual(report["clocks"]["byLane"]["full"]["coldN"], 8)
        self.assertEqual(report["clocks"]["byLane"]["full"]["warmN"], 72)
        self.assertEqual(report["clocks"]["byLane"]["full"]["warmMedianMs"], 163.8717041015625)
        self.assertEqual(report["clocks"]["byLane"]["route"]["warmMedianMs"], 132.4222412109375)
        self.assertEqual(report["clocks"]["byLane"]["neutral"]["warmMedianMs"], 147.0968017578125)
        self.assertTrue(all("totalMs" not in pair for pair in report["pairs"]))
        self.assertTrue(all(pair["actual"]["calls"] is None for pair in report["pairs"]))
        self.assertTrue(all(pair["actualRendererClaimAllowed"] is False for pair in report["pairs"]))
        dui = [pair for pair in report["pairs"] if pair["workload"] == "dui-site"]
        self.assertEqual(len(dui), 40)
        self.assertTrue(all(pair["memoClaimAllowed"] for pair in dui))
        self.assertTrue(all(pair["archiveVerified"] is True for pair in dui))
        self.assertTrue(all(pair["archiveProvenance"] == "manifest-file-sha-no-strip" for pair in dui))
        self.assertTrue(all(pair["archiveSha256"] == "a34ba41038ff459f0c8ddbe68e48b938c9f456898bb43ec9daf626bb416e5b16" for pair in dui))
        self.assertTrue(all(pair["expectedRoots"] == ["index.html#document"] for pair in dui))
        astro = [pair for pair in report["pairs"] if pair["workload"] == "astro-paper"]
        self.assertEqual(sum(pair["memoClaimAllowed"] for pair in astro), 4)
        astro_cold = next(pair for pair in astro if pair["width"] == 1440 and pair["index"] == 1 and pair["lane"] == "route")
        astro_warm = next(pair for pair in astro if pair["width"] == 1440 and pair["index"] == 2 and pair["lane"] == "route")
        self.assertTrue(astro_cold["memoClaimAllowed"])
        self.assertEqual(astro_cold["expectedRoots"], ["astro:/"])
        self.assertEqual(astro_cold["reasons"], [])
        self.assertEqual(
            astro_warm["reasons"],
            ["duplicate-memo-evaluations", "extra-memo-evaluations", "unproven-full-control"],
        )
        self.assertEqual(astro_warm["expectedRoots"], ["astro:/"])
        admin = [pair for pair in report["pairs"] if pair["workload"] == "shadcn-admin"]
        self.assertEqual(len(admin), 40)
        self.assertTrue(all(pair["memoClaimAllowed"] is False for pair in admin))
        self.assertTrue(all(pair["primaryReason"] == "duplicate-root" for pair in admin))
        self.assertTrue(all("model-disagreement" in pair["reasons"] for pair in admin))
        self.assertTrue(all("missing-mapping" not in pair["reasons"] for pair in admin))
        self.assertTrue(all(pair["expectedRoots"] is None for pair in admin))
        store = [pair for pair in report["pairs"] if pair["workload"] == "shadcn-store"]
        self.assertEqual(len(store), 40)
        self.assertTrue(all(pair["memoClaimAllowed"] for pair in store))
        self.assertTrue(all(pair["expectedRoots"] == ["next-app-router:/users#route"] for pair in store))
        self.assertTrue(all(pair["reasons"] == [] for pair in store))
        self.assertEqual(sum(report["claims"]["memoEvaluation"]["primaryReasonCounts"].values()), 76)


if __name__ == "__main__":
    unittest.main()
