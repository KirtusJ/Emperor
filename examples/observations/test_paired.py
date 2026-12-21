"""Exercise the command as a standalone Python program."""

import subprocess
import sys
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent


def run(data, plan=HERE / "intended.txt"):
    return subprocess.run(
        [sys.executable, "-I", "-S", HERE / "paired.py", plan, data],
        capture_output=True,
    )


class PairedTests(unittest.TestCase):
    def test_same_scalar(self):
        for name, coverage, used, bounds, full in [
            ("partial", "1/3", "2", "[-11/3, 3]", "unknown"),
            ("two", "2/3", "1,2", "[2/3, 4]", "unknown"),
            ("complete", "3/3", "1,2,3", "[4, 4]", "4"),
        ]:
            with self.subTest(name=name):
                result = run(HERE / f"{name}.csv")
                self.assertEqual(result.returncode, 0, result.stderr)
                first, *rest = result.stdout.splitlines()
                self.assertEqual(first, b"observed_mean=4")
                self.assertEqual(rest, [
                    f"coverage={coverage}".encode(), f"used={used}".encode(),
                    f"full_bounds={bounds}".encode(), f"full_mean={full}".encode(),
                ])

    def test_reduced_both(self):
        result = run(HERE / "reduced.csv")
        self.assertEqual(result.returncode, 2)
        self.assertEqual(result.stdout, b"")
        self.assertIn(b"missing occasions: 1, 3", result.stderr)

    def trial(self, rows, ids="1\n2\n3\n"):
        with TemporaryDirectory() as temp:
            data, plan = Path(temp) / "data.csv", Path(temp) / "ids.txt"
            data.write_text("occasion,A,B\n" + rows, encoding="utf-8")
            plan.write_text(ids, encoding="utf-8")
            return run(data, plan)

    def test_endpoint_completions_in_reverse_order(self):
        for x, y, mean in [(10, 0, "-11/3"), (0, 10, "3")]:
            result = self.trial(f"3,{y},9\n2,7,3\n1,4,{x}\n")
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(result.stdout.splitlines()[-1], f"full_mean={mean}".encode())

    def test_no_pairs(self):
        result = self.trial("1,0.1,\n2,,0.2\n3,,\n")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.splitlines(), [
            b"observed_mean=undefined", b"coverage=0/3", b"used=",
            b"full_bounds=[-67/10, 199/30]", b"full_mean=unknown",
        ])

    def test_reject_bad_inputs(self):
        for row in ("1,4", "1,NaN,3", "1,10.01,3", "1,4,0\n2,7,3", "1,4,0\n4,1,1"):
            with self.subTest(row=row):
                result = self.trial(f"{row}\n2,7,3\n3,10,6\n")
                self.assertEqual(result.returncode, 2)
                self.assertEqual(result.stdout, b"")
        for plan, rows in [("", ""), ("1\n1\n", "1,4,0\n")]:
            self.assertEqual(self.trial(rows, plan).returncode, 2)


if __name__ == "__main__":
    unittest.main()
