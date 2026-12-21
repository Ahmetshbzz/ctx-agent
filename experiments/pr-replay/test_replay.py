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
