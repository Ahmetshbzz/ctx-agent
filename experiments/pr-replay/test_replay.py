import subprocess
import sys
import tempfile
from pathlib import Path
import unittest

from replay import classify, compare


class ReplayTest(unittest.TestCase):
    def test_port_only_failure(self):
        self.assertEqual(classify(True, True, True, False, True), "port regression avoided")
        self.assertEqual(classify(True, True, True, False, False), "port regression")

    def test_upstream_fix_and_regressions(self):
        self.assertEqual(classify(False, True, True, True, True), "already passes upstream")
        self.assertEqual(classify(False, True, False, True, False), "lost fix")
        self.assertEqual(classify(True, True, True, True, False), "regression")
        self.assertEqual(classify(False, True, False, True, True), "fixed")

    def test_incomplete_or_skipped_checks_are_errors(self):
        for bad in [{}, {"x": None}, {"x": 1}, {"y": True}]:
            with self.assertRaises(ValueError):
                compare([{"x": True}] * 4 + [bad])

    def test_cli_rejects_duplicate_names_even_when_last_result_passes(self):
        with tempfile.TemporaryDirectory() as directory:
            file = Path(directory) / "candidate.json"
            file.write_text('{"check": false, "check": true}', encoding="utf-8")
            process = subprocess.run(
                [sys.executable, str(Path(__file__).with_name("replay.py")), *([str(file)] * 5)],
                capture_output=True,
                text=True,
            )
            self.assertEqual(process.returncode, 2)
            self.assertIn("Duplicate check name", process.stderr)
            self.assertIn("candidate.json", process.stderr)
            self.assertEqual(process.stdout, "")
