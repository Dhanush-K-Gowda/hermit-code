#!/usr/bin/env python3
"""Functional tests for the eval runner. Run: python3 -m unittest evals.test_run_evals
or python3 evals/test_run_evals.py"""
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import run_evals


def fake_task(verify):
    return {"id": "fake", "dir": Path(tempfile.mkdtemp()), "verify": verify}


class ParseSummary(unittest.TestCase):
    def test_extracts_last_json_line(self):
        out = 'banner\n{"outcome":"done","steps":1}\nnoise\n' \
              '{"outcome":"verified","steps":3,"prompt_tokens":10,"completion_tokens":2}\n'
        s = run_evals.parse_json_summary(out)
        self.assertEqual(s["outcome"], "verified")
        self.assertEqual(s["steps"], 3)

    def test_missing_returns_empty(self):
        self.assertEqual(run_evals.parse_json_summary("no json here"), {})


class Verify(unittest.TestCase):
    def test_pass_and_fail(self):
        with tempfile.TemporaryDirectory() as d:
            ok, _ = run_evals.run_verify(fake_task("true"), Path(d))
            bad, _ = run_evals.run_verify(fake_task("false"), Path(d))
            self.assertTrue(ok)
            self.assertFalse(bad)

    def test_timeout_is_failure(self):
        with tempfile.TemporaryDirectory() as d:
            ok, out = run_evals.run_verify(fake_task("sleep 5"), Path(d), timeout=1)
            self.assertFalse(ok)
            self.assertIn("timed out", out)


class Summarize(unittest.TestCase):
    def test_counts_and_medians(self):
        results = [
            {"model": "m1", "passed": True, "wall_seconds": 10.0,
             "prompt_tokens": 100, "completion_tokens": 50},
            {"model": "m1", "passed": False, "wall_seconds": 20.0,
             "prompt_tokens": 300, "completion_tokens": 50},
            {"model": "m2", "passed": True, "wall_seconds": 5.0,
             "prompt_tokens": None, "completion_tokens": None},
        ]
        table = run_evals.summarize(results)
        self.assertIn("| `m1` | 1/2 | 0 | 15.0 | 250 |", table)
        self.assertIn("| `m2` | 1/1 | 0 | 5.0 | - |", table)

    def test_errors_excluded_from_pass_rate(self):
        results = [
            {"model": "m", "passed": True, "error": None, "wall_seconds": 10.0,
             "prompt_tokens": 1, "completion_tokens": 1},
            {"model": "m", "passed": False, "error": "hermit exited 2",
             "wall_seconds": 0.0, "prompt_tokens": None, "completion_tokens": None},
        ]
        self.assertIn("| `m` | 1/1 | 1 | 10.0 | 2 |", run_evals.summarize(results))


class HarnessErrors(unittest.TestCase):
    def run_with_bin(self, script):
        with tempfile.TemporaryDirectory() as d:
            fake = Path(d) / "hermit"
            fake.write_text("#!/bin/sh\n" + script)
            fake.chmod(0o755)
            task = run_evals.load_tasks(["py-lru-cache"])[0]
            return run_evals.run_one(task, "m", str(fake), None, 30)

    def test_crash_without_summary_is_error_not_model_fail(self):
        r = self.run_with_bin("echo \"error: unexpected argument '--json' found\" >&2; exit 2\n")
        self.assertFalse(r["passed"])
        self.assertIn("unexpected argument", r["error"])

    def test_missing_binary_is_error(self):
        task = run_evals.load_tasks(["py-lru-cache"])[0]
        r = run_evals.run_one(task, "m", "/nonexistent/hermit", None, 30)
        self.assertIn("not found", r["error"])

    def test_normal_run_has_no_error(self):
        r = self.run_with_bin('echo \'{"outcome":"done","steps":1,"prompt_tokens":1,"completion_tokens":1}\'\n')
        self.assertIsNone(r["error"])
        self.assertFalse(r["passed"])  # did nothing, so verify fails: a real model fail


class TaskCatalogue(unittest.TestCase):
    def test_twenty_tasks_unique_ids(self):
        tasks = run_evals.load_tasks()
        self.assertEqual(len(tasks), 20)
        self.assertEqual(len({t["id"] for t in tasks}), 20)
        for t in tasks:
            self.assertTrue((t["dir"] / "starter").is_dir(), t["id"])
            self.assertTrue(
                (run_evals.EVALS_DIR / "solutions" / t["id"]).is_dir(), t["id"])


if __name__ == "__main__":
    unittest.main()
