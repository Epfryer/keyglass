import unittest
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
from model_scout import aggregate, pareto, recommend


class ScoutTest(unittest.TestCase):
    def setUp(self):
        self.rows = [
            {"model": "good", "id": "a", "accuracy": 3, "helpful": 2, "style": 1},
            {"model": "good", "id": "b", "accuracy": 3, "helpful": 2, "style": 1},
        ]

    def test_aggregate_measures_quality_cost_speed_and_coverage(self):
        m = aggregate("good", {"model": "good", "cost": 0.02, "secs": 12, "items": {"a": {}, "b": {}}}, self.rows, 2)
        self.assertAlmostEqual(m["quality"], 1.0)
        self.assertAlmostEqual(m["coverage"], 1.0)
        self.assertAlmostEqual(m["seconds_per_item"], 6.0)
        self.assertAlmostEqual(m["cost_per_1000"], 10.0)

    def test_missing_answers_count_against_coverage_and_quality(self):
        m = aggregate("partial", {"model": "partial", "cost": 0.01, "secs": 4, "items": {"a": {}}}, [], 2)
        self.assertEqual(m["coverage"], 0.5)
        self.assertEqual(m["quality"], 0.0)

    def test_quality_floor_rejects_cheap_but_wrong_candidate(self):
        good = {"model": "good", "quality": 0.9, "cost_per_1000": 4, "seconds_per_item": 10, "coverage": 1}
        bad = {"model": "bad", "quality": 0.5, "cost_per_1000": 0.01, "seconds_per_item": 0.1, "coverage": 1}
        self.assertEqual(recommend([good, bad], "writer")["model"], "good")

    def test_task_profiles_choose_expected_tradeoff(self):
        slow_cheap = {"model": "cheap", "quality": 0.92, "cost_per_1000": 1, "seconds_per_item": 30, "coverage": 1}
        fast_costly = {"model": "fast", "quality": 0.92, "cost_per_1000": 8, "seconds_per_item": 2, "coverage": 1}
        self.assertEqual(recommend([slow_cheap, fast_costly], "writer")["model"], "cheap")
        self.assertEqual(recommend([slow_cheap, fast_costly], "fast")["model"], "fast")

    def test_no_candidate_above_quality_floor_returns_no_winner(self):
        bad = {"model": "bad", "quality": 0.4, "cost_per_1000": 0.01, "seconds_per_item": 0.1, "coverage": 1}
        self.assertIsNone(recommend([bad], "reviewer"))

    def test_pareto_excludes_dominated_candidates(self):
        a = {"model": "a", "quality": 0.9, "cost_per_1000": 3, "seconds_per_item": 5, "coverage": 1}
        b = {"model": "b", "quality": 0.8, "cost_per_1000": 5, "seconds_per_item": 8, "coverage": 1}
        c = {"model": "c", "quality": 0.95, "cost_per_1000": 8, "seconds_per_item": 7, "coverage": 1}
        self.assertEqual({m["model"] for m in pareto([a, b, c])}, {"a", "c"})

    def test_ties_are_deterministic_by_model_name(self):
        a = {"model": "alpha", "quality": 0.9, "cost_per_1000": 3, "seconds_per_item": 5, "coverage": 1}
        b = {**a, "model": "beta"}
        self.assertEqual(recommend([b, a], "writer")["model"], "alpha")


if __name__ == "__main__":
    unittest.main()
