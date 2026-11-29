#!/usr/bin/env python3
"""Gates for the AstroPaper double memo walk. Historical files only."""

import subprocess
import unittest
from pathlib import Path

import cause


OVERLAY = Path(__file__).resolve().parents[1] / "invalidation-paired" / "overlay.py"
RUNNER = Path(__file__).resolve().parents[1] / "invalidation-workloads" / "run.mjs"
PIN = cause.PIN


class HistoricalWalks(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.report = cause.classify()

    def test_warm_full_lane_is_two_sequential_walks_of_the_mounted_roots(self):
        rows = self.report["astroFull"]
        self.assertEqual(len(rows), 20)
        cold = [row for row in rows if row["first"]]
        warm = [row for row in rows if not row["first"]]
        self.assertEqual(len(cold), 2)
        self.assertEqual(len(warm), 18)
        for row in cold:
            self.assertEqual(row["walks"], 1)
            self.assertEqual(row["roots"], 45)
            self.assertEqual(row["mounted"], 45)
        for row in warm:
            self.assertEqual(row["walks"], 2)
            self.assertTrue(row["sequential"])
            self.assertEqual(row["roots"], 45)
            self.assertEqual(row["mounted"], 45)
            self.assertEqual(row["affected"], 45)
            self.assertTrue(row["mountOrder"])
        self.assertEqual({row["kind"] for row in rows}, {"patch"})
        self.assertEqual({row["lane"] for row in rows}, {"full"})
        self.assertEqual(self.report["astroFullSteps"], [2] * 19)
        self.assertEqual([row["revision"] for row in rows if row["width"] == 390 and row["first"]], [21])

    def test_route_and_neutral_double_only_the_affected_root(self):
        for lane, rows in self.report["astroSelective"].items():
            self.assertEqual(len(rows), 20, lane)
            for row in rows:
                self.assertEqual(row["kind"], "patch")
                self.assertEqual(row["mounted"], 45)
                self.assertEqual(row["affected"], ["astro:/"])
                if row["first"]:
                    self.assertEqual(row["renders"], ["astro:/"])
                else:
                    self.assertEqual(row["renders"], ["astro:/", "astro:/"])

    def test_store_and_admin_have_the_same_revision_step_and_one_pass(self):
        store = self.report["otherFull"]["shadcn-store"]
        admin = self.report["otherFull"]["shadcn-admin"]
        for workload, body in self.report["otherFull"].items():
            self.assertEqual(body["steps"], [2] * 19, workload)
            self.assertEqual(body["kinds"], ["patch"], workload)
            self.assertLess(body["extract"]["warmMax"], cause.SLEEP_MS, workload)
        self.assertEqual(store["walks"], [1] * 20)
        self.assertEqual(store["calls"], [32] * 20)
        # Admin repeats one shared component inside a single pass. A second pass would double 29.
        self.assertEqual(admin["calls"], [29] * 20)
        self.assertEqual(admin["walks"], [None] * 20)
        for bounds in self.report["astroExtract"].values():
            self.assertGreater(bounds["warmMin"], cause.SLEEP_MS)


class PatchVersusSnapshot(unittest.TestCase):
    def test_two_patch_responses_run_the_callback_twice(self):
        roots = ["astro:/", "astro:/404"]
        model = {"initial": True}
        patch = {
            "kind": "patch",
            "revision": 2,
            "patch": {"invalidationLane": "full", "affectedComponents": roots},
        }
        later = {
            "kind": "patch",
            "revision": 3,
            "patch": {"invalidationLane": "full", "affectedComponents": roots},
        }
        runs, kinds = cause.callback_runs(model, roots, [patch, later])
        self.assertEqual(kinds, ["patch", "patch"])
        self.assertEqual({len(value) for value in runs.values()}, {2})

    def test_a_route_patch_pair_runs_only_the_affected_root(self):
        roots = ["astro:/", "astro:/404"]
        responses = [
            {
                "kind": "patch",
                "revision": revision,
                "patch": {"invalidationLane": "route", "affectedComponents": ["astro:/"]},
            }
            for revision in (2, 3)
        ]
        runs, _ = cause.callback_runs({"initial": True}, roots, responses)
        self.assertEqual(len(runs["astro:/"]), 2)
        self.assertEqual(runs["astro:/404"], [])

    def test_a_decode_snapshot_does_not_run_the_callback(self):
        roots = ["astro:/", "astro:/404"]
        raw = {"kind": "snapshot", "revision": 2, "model": {"decoded": True}}
        runs, kinds = cause.callback_runs({"initial": True}, roots, [raw])
        self.assertEqual(kinds, ["decode-snapshot"])
        self.assertEqual(runs, {root: [] for root in roots})

    def test_a_snapshot_that_still_has_a_patch_runs_once(self):
        roots = ["astro:/"]
        raw = {
            "kind": "snapshot",
            "revision": 4,
            "model": {"decoded": True},
            "patch": {"invalidationLane": "full", "affectedComponents": roots},
            "graphPatch": {"screens": {}},
        }
        runs, kinds = cause.callback_runs({"initial": True}, roots, [raw])
        self.assertEqual(kinds, ["patch-on-snapshot"])
        self.assertEqual(len(runs["astro:/"]), 1)

    def test_pinned_sources_still_have_those_branches(self):
        hook = _show("apps/canvas/src/features/model/useSourceModelHotReload.ts")
        self.assertIn('if (raw.kind === "snapshot" && raw.model)', hook)
        self.assertIn("if (raw.patch && raw.graphPatch)", hook)
        self.assertIn("model = nextModel;", hook)
        self.assertIn('raw.kind === "patch"', hook)
        frame = _show("apps/canvas/src/features/model/ApproximateModelFrame.tsx")
        self.assertIn("[renderer, model, componentId, width, height, colorScheme, assetUrl, input]", frame)
        server = _show("crates/dui/src/viewer/hot_reload.rs")
        self.assertIn('body["kind"] = json!("snapshot")', server)
        self.assertIn('body["kind"] = json!("patch")', server)
        self.assertIn("if !model_changed {", server)
        overlay = OVERLAY.read_text()
        self.assertIn('if (laneMode.get(model) === "full") return model;', overlay)
        self.assertIn('if (lane === "full") return;', overlay)
        self.assertIn("[renderer, laneKey, componentId, width, height, colorScheme, assetUrl, input]", overlay)
        runner = RUNNER.read_text()
        reset = runner.index("window.__duiRendered = []")
        edit = runner.index("fs.writeFileSync(abs, next)")
        wire = runner.index('event.kind === "patch"')
        restore = runner.index("fs.writeFileSync(abs, original)")
        pause = runner.index("await sleep(150)")
        self.assertLess(reset, edit)
        self.assertLess(edit, wire)
        self.assertLess(wire, restore)
        self.assertLess(restore, pause)


def _show(path):
    return subprocess.check_output(["git", "show", f"{PIN}:{path}"], text=True)


if __name__ == "__main__":
    unittest.main()
