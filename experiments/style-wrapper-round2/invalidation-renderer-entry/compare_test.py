#!/usr/bin/env python3
"""Identity comparison cases. No canvas and no acceptance threshold."""

import json
import tempfile
import unittest
from pathlib import Path

import compare


def invocation(seq, phase, instance, component, stale=False, error=None):
    record = {
        "seq": seq,
        "phase": phase,
        "instance": instance,
        "componentId": component,
        "modelStamp": 2,
        "stale": stale,
    }
    if phase == "return":
        record["outputStamp"] = "abcdef01"
    if error:
        record["error"] = error
    return record


def sample(index, changed, records, agrees=True, mounted=None):
    return {
        "index": index,
        "modelAgrees": agrees,
        "mountedBefore": mounted if mounted is not None else [card for card in changed] + ["route:/other"],
        "changedCards": [{"id": card} for card in changed],
        "rendererInvocations": records,
    }


def pair(instance, component, seq=1, stale=False):
    return [
        invocation(seq, "entry", instance, component),
        invocation(seq, "return", instance, component, stale=stale),
    ]


class CompareTest(unittest.TestCase):
    def test_exact_match_completes(self):
        records = pair("route:/403", "errors.tsx#Route")
        row = compare.comparison_row("shadcn-admin", "route", 1440, 1, sample(1, ["route:/403"], records), sample(1, ["route:/403"], records))
        self.assertTrue(row["comparisonCompleted"])
        self.assertTrue(row["agreement"])
        self.assertEqual(row["missingEvidence"], [])
        self.assertIsNone(row["acceptanceThreshold"] if "acceptanceThreshold" in row else None)

    def test_shared_component_ids_stay_distinct(self):
        records = pair("route:/401", "errors.tsx#Route", 1) + pair("route:/403", "errors.tsx#Route", 2)
        full = sample(1, ["route:/403"], pair("route:/403", "errors.tsx#Route"))
        row = compare.comparison_row("shadcn-admin", "neutral", 390, 2, full, sample(1, ["route:/403"], records, mounted=["route:/401", "route:/403"]))
        self.assertTrue(row["comparisonCompleted"])
        self.assertFalse(row["agreement"])
        self.assertEqual(row["returnedInstances"], ["route:/401", "route:/403"])
        self.assertEqual(row["extraInstances"], ["route:/401"])
        self.assertEqual(row["sharedComponents"][0]["componentId"], "errors.tsx#Route")
        self.assertEqual(len(row["sharedComponents"][0]["instances"]), 2)

    def test_repeated_invocation_keeps_one_instance(self):
        records = pair("route:/", "index.html#document", 1) + pair("route:/", "index.html#document", 2)
        full = sample(1, ["route:/"], pair("route:/", "index.html#document"))
        row = compare.comparison_row("dui-site", "route", 1440, 3, full, sample(1, ["route:/"], records, mounted=["route:/"]))
        self.assertTrue(row["agreement"])
        self.assertEqual(row["repeatCounts"], {"route:/": 2})
        self.assertEqual(row["returnedInstances"], ["route:/"])

    def test_fresh_model_mismatch_still_completes(self):
        records = pair("route:/403", "errors.tsx#Route")
        full = sample(1, ["route:/403"], records, agrees=False)
        lane = sample(1, ["route:/403"], records, agrees=False)
        row = compare.comparison_row("shadcn-admin", "route", 1440, 4, full, lane)
        self.assertTrue(row["comparisonCompleted"])
        self.assertTrue(row["freshModelMismatch"])
        self.assertTrue(row["agreement"])

    def test_stale_output_is_kept(self):
        records = pair("route:/users", "users.tsx#Users", stale=True)
        full = sample(1, ["route:/users"], records)
        row = compare.comparison_row("shadcn-store", "neutral", 390, 5, full, sample(1, ["route:/users"], records))
        self.assertTrue(row["comparisonCompleted"])
        self.assertEqual(row["staleInstances"], ["route:/users"])
        self.assertIn("route:/users", row["returnedInstances"])
        self.assertTrue(row["agreement"])

    def test_error_is_not_a_return(self):
        records = [
            invocation(1, "entry", "route:/", "index.html#document"),
            invocation(1, "error", "route:/", "index.html#document", error="TypeError"),
        ]
        full = sample(1, ["route:/"], pair("route:/", "index.html#document"))
        row = compare.comparison_row("dui-site", "neutral", 1440, 6, full, sample(1, ["route:/"], records))
        self.assertTrue(row["comparisonCompleted"])
        self.assertFalse(row["agreement"])
        self.assertEqual(row["errorInstances"], ["route:/"])
        self.assertEqual(row["missingFromExpected"], ["route:/"])

    def test_empty_instance_is_missing_evidence(self):
        records = pair("", "index.html#document")
        full = sample(1, ["route:/"], pair("route:/", "index.html#document"))
        row = compare.comparison_row("dui-site", "route", 1440, 7, full, sample(1, ["route:/"], records))
        self.assertTrue(row["comparisonCompleted"])
        self.assertFalse(row["agreement"])
        self.assertIn("missing-instance", row["missingEvidence"])
        self.assertNotIn("index.html#document", row["returnedInstances"])

    def test_unclosed_entry(self):
        records = [invocation(1, "entry", "route:/", "index.html#document")]
        full = sample(1, ["route:/"], pair("route:/", "index.html#document"))
        row = compare.comparison_row("astro-paper", "route", 1440, 8, full, sample(1, ["route:/"], records))
        self.assertIn("unclosed-invocation", row["missingEvidence"])
        self.assertFalse(row["agreement"])
        self.assertTrue(row["comparisonCompleted"])

    def test_absent_full_control_completes(self):
        row = compare.comparison_row("astro-paper", "neutral", 390, 9, None, sample(1, ["astro:/"], pair("astro:/", "astro#page")))
        self.assertTrue(row["comparisonCompleted"])
        self.assertFalse(row["agreement"])
        self.assertIn("full-control-absent", row["missingEvidence"])

    def test_hypothesis_mismatch_completes(self):
        full = sample(1, ["route:/"], pair("route:/", "index.html#document"))
        lane = sample(1, ["route:/", "route:/cli.html"], pair("route:/", "index.html#document") + pair("route:/cli.html", "cli.html#document", 2))
        row = compare.comparison_row("dui-site", "route", 1440, 10, full, lane)
        self.assertTrue(row["comparisonCompleted"])
        self.assertFalse(row["agreement"])
        self.assertEqual(row["extraInstances"], ["route:/cli.html"])

    def test_report_does_not_reuse_historical_memo_count(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            report = compare.summarize([])
            self.assertEqual(report["historicalMemoClaims"]["allowed"], 84)
            self.assertEqual(report["historicalMemoClaims"]["of"], 160)
            self.assertTrue(report["historicalMemoClaims"]["notThisRun"])
            self.assertIsNone(report["acceptanceThreshold"])
            self.assertEqual(report["agreement"]["total"], 0)
            self.assertEqual(report["comparisons"], 0)
            out = root / "comparison.json"
            out.write_text(json.dumps(report))
            loaded = json.loads(out.read_text())
            self.assertNotEqual(loaded["agreement"]["total"], 84)


if __name__ == "__main__":
    unittest.main()
