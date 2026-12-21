"""Black-box tests, interoperability vectors and narrowly scoped fault injection."""

import hashlib
import json
import os
from pathlib import Path
import random
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import emperor


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def reference(files):
    """Construct the documented receipt without calling production helpers."""
    return b"".join(sorted((digest(value).encode() + b" *" + name.encode() + b"\n"
                           for name, value in files.items()),
                           key=lambda line: line[66:]))


class InventoryTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.base = Path(folder.name)
        self.root = self.base / "files"
        self.root.mkdir()
        self.receipt = self.base / "SHA256SUMS"

    def write(self, name, data):
        path = self.root / name
        path.parent.mkdir(exist_ok=True, parents=True)
        path.write_bytes(data)
        return path

    def cli(self, code, status, *args):
        result = subprocess.run([sys.executable, "-IBS", emperor.__file__, *args],
                                cwd=self.base, capture_output=True, timeout=20)
        self.assertEqual(result.returncode, code, (result.stdout, result.stderr))
        self.assertEqual(result.stderr, b"")
        self.assertEqual(len(result.stdout.splitlines()), 1)
        obj = json.loads(result.stdout)
        self.assertEqual(obj["status"], status)
        return obj

    def test_gnu_binary_mode_vector(self):
        # Independently generated with GNU sha256sum -b on Git for Windows.
        self.write("out/answer.txt", b"42\n")
        self.write("in/source data.bin", b"alpha\x00omega\n")
        wanted = "0f16bbc7ddd91156a6e25e4c0b9cc79f9577cf7fb5b9e69d69a0e31dfa656823"
        info = self.cli(0, "prepared", "prepare", self.root, "--receipt", self.receipt)
        self.assertEqual(info, {"id": wanted, "files": 2, "status": "prepared"})
        self.assertEqual(digest(self.receipt.read_bytes()), wanted)
        self.cli(0, "match", "check", self.root, "--receipt", self.receipt, "--expect", wanted)

    def test_stale_receipt_does_not_diagnose_the_directory(self):
        self.write("a", b"alpha\n")
        self.write("b", b"beta\n").rename(self.root / "c")
        old = reference({"a": b"alpha\n", "b": b"beta\n"})
        current = reference({"a": b"alpha\n", "c": b"beta\n"})
        self.receipt.write_bytes(old)
        for document in (old, current):
            args = ("check", self.root, "--expect", digest(document))
            if document == old:
                diff = self.cli(1, "inventory_mismatch", *args)
                self.assertNotIn("missing", diff)
                diff = self.cli(1, "inventory_mismatch", *args, "--receipt", self.receipt)
                self.assertEqual((diff["missing"], diff["extra"], diff["changed"]), (["b"], ["c"], []))
            else:
                self.cli(0, "match", *args)
                error = self.cli(1, "receipt_mismatch", *args, "--receipt", self.receipt)
                self.assertEqual(error, {"status": "receipt_mismatch"})

    def test_receipt_rejected_before_reading_contents_of_tree(self):
        self.write("a", b"1")
        self.receipt.write_bytes(b"\xff")
        with patch.object(emperor, "_inventory", side_effect=AssertionError):
            result = emperor.check(self.root, expect="0" * 64, receipt=self.receipt)
        self.assertEqual(result, {"status": "receipt_mismatch"})

    def test_same_result_different_inputs_and_extra_file(self):
        self.write("out", b"4")
        self.write("A", b"4,7,\n")
        self.write("B", b",3,9\n")
        old = emperor.prepare(self.root, receipt=self.receipt)["id"]
        self.write("B", b",3,1\n")
        new = emperor.check(self.root, expect=old, receipt=self.receipt)
        self.assertEqual((new["changed"], new["extra"], new["missing"]), (["B"], [], []))
        self.write("notes.tmp", b"unlisted")
        diff = emperor.check(self.root, expect=old, receipt=self.receipt)
        self.assertEqual(diff["extra"], ["notes.tmp"])
        self.assertEqual(diff["changed"], ["B"])

    def test_wrong_output_still_matches_and_notes_stay_external(self):
        self.write("result", b"old answer")
        self.write("program.py", b"raise SystemExit('would not produce this answer')")
        wanted = emperor.prepare(self.root)["id"]
        mirror = self.base / "comments" / wanted / "result" / "note.md"
        mirror.parent.mkdir(parents=True)
        for data in (b"trust this", b"\x00\xff"):
            mirror.write_bytes(data)
            self.assertEqual(emperor.check(self.root, expect=wanted)["status"], "match")
        self.assertEqual(mirror.read_bytes(), b"\x00\xff")

    def test_same_empty_files_are_different_roles(self):
        x = self.write("sentinel", b"")
        self.write("letter", b"")
        old = emperor.prepare(self.root)["id"]
        x.rename(self.root / "flag")
        self.assertEqual(emperor.check(self.root, expect=old)["status"], "inventory_mismatch")

    def test_replaced_bundle(self):
        self.write("values", b"1")
        first = emperor.prepare(self.root)["id"]
        self.write("values", b"2")
        second = emperor.prepare(self.root, receipt=self.receipt)["id"]
        self.assertEqual(emperor.check(self.root, expect=first)["status"], "inventory_mismatch")
        self.assertEqual(emperor.check(self.root, expect=first, receipt=self.receipt)["status"],
                         "receipt_mismatch")
        self.assertEqual(emperor.check(self.root, expect=second, receipt=self.receipt)["status"],
                         "match")

    def test_representation(self):
        script = self.write("a.py", b"pass\n")
        wanted = emperor.prepare(self.root, receipt=self.receipt)["id"]
        if os.name == "posix":
            script.chmod(0o755)
        (self.root / "empty").mkdir()
        os.utime(script, (1_600_000_000, 1_600_000_000))
        self.assertEqual(emperor.check(self.root, expect=wanted)["status"], "match")
        script.write_bytes(b"pass\r\n")
        self.assertEqual(emperor.check(self.root, expect=wanted, receipt=self.receipt)["changed"],
                         ["a.py"])

    def test_errors_do_not_overwrite_or_prepare_partial_trees(self):
        self.cli(2, "error", "prepare", self.root)
        self.write("x", b"x")
        self.receipt.write_bytes(b"preserve")
        self.cli(2, "error", "prepare", self.root, "--receipt", self.receipt)
        self.assertEqual(self.receipt.read_bytes(), b"preserve")
        self.cli(2, "error", "prepare", self.root, "--receipt", self.root / "new")
        self.assertFalse((self.root / "new").exists())
        self.write("bad#name", b"x")
        with self.assertRaises(emperor.InventoryError):
            emperor.prepare(self.root)

    def test_invalid_arguments(self):
        self.write("file", b"value")
        valid = emperor.prepare(self.root)["id"]
        self.cli(2, "error", "prepare", "")
        self.cli(2, "error", "check", "", "--expect", valid)
        with self.assertRaises(emperor.InventoryError):
            emperor.prepare("")
        for args in ((), ("--expect", "X"*64), ("--exp", valid),
                     ("--expect", "0"*64, "--expect", valid)):
            self.cli(2, "error", "check", self.root, *args)

    def test_receipt_grammar_even_for_matching_receipt_id(self):
        self.write("f", b"f")
        line = reference({"f": b"f"})
        for raw in (b"", b"\xff\n", line[:-1], line.replace(b"\n", b"\r\n"),
                    line.replace(b" *", b"  "), line.upper(), line * 2,
                    line.replace(b"*f", b"*g") + line):
            with self.subTest(raw=raw):
                self.receipt.write_bytes(raw)
                with self.assertRaises(ValueError):
                    emperor.check(self.root, expect=digest(raw), receipt=self.receipt)

    def test_name_rules(self):
        for paths in [["A", "a"], ["A/1", "a/2"], ["x", "x/y"], ["x/y", "x"],
                      ["A/B", "a"], ["a/../b"], ["."], ["./f"], [".."], ["/x"],
                      ["NUL.png"], ["a//b"], ["-"], ["a."], ["a "], [" f"], ["p:q"],
                      ["q\\"], ["b\x00c"], ["AUX"], ["abc\tdef"], ["ä"], ["x"*129],
                      ["/".join(["d"] * (emperor.MAX_DEPTH + 1))]]:
            with self.subTest(paths=paths), self.assertRaises(ValueError):
                emperor._decode(reference(dict.fromkeys(paths, b"")))

    def test_limits(self):
        self.write("reports/report", b"12345")
        with patch.object(emperor, "MAX_ENTRIES", 1), self.assertRaises(ValueError):
            emperor.prepare(self.root)
        with patch.object(emperor, "MAX_DEPTH", 1), self.assertRaises(ValueError):
            emperor.prepare(self.root)
        with patch.object(emperor, "MAX_PATH", 8), self.assertRaises(ValueError):
            emperor.prepare(self.root)
        with patch.object(emperor, "MAX_RECEIPT", 8):
            self.receipt.write_bytes(b"x"*9)
            with self.assertRaises(ValueError):
                emperor.check(self.root, expect="a"*64, receipt=self.receipt)

    def test_link_rejection(self):
        original = self.write("x", b"123")
        try:
            os.link(original, self.root / "also")
        except OSError as exc:
            self.skipTest(str(exc))
        with self.assertRaises(ValueError):
            emperor.prepare(self.root)

    @unittest.skipUnless(os.name == "posix", "requires POSIX special files")
    def test_special_files(self):
        original = self.write("x", b"payload")
        link = self.root / "linked"
        link.symlink_to(original)
        with self.assertRaises(ValueError):
            emperor.prepare(self.root)
        link.unlink()
        os.mkfifo(link)
        with self.assertRaises(ValueError):
            emperor.prepare(self.root)

    def test_changed_during_measurement(self):
        path = self.write("a", b"a")
        real = hashlib.file_digest

        def mutate(src, algorithm):
            result = real(src, algorithm)
            with path.open("ab") as writer:
                writer.write(b"new")
            return result

        with patch.object(emperor.hashlib, "file_digest", mutate):
            with self.assertRaises(emperor.InventoryError):
                emperor.prepare(self.root, receipt=self.receipt)
        self.assertFalse(self.receipt.exists())

    def test_stale_result_can_match(self):
        # Both scripts here are fixed test literals. Emperor runs neither.
        program = self.write("task.py", b"print('mean=4 coverage=1/3')\n")
        def run_task():
            return subprocess.check_output([sys.executable, "-IBS", program],
                                           cwd=self.root, timeout=10)
        result = self.write("out.txt", run_task())
        program.write_bytes(b"print('mean=4 coverage=3/3')\n")
        expected = emperor.prepare(self.root, receipt=self.receipt)["id"]
        self.assertEqual(emperor.check(self.root, expect=expected,
                                       receipt=self.receipt)["status"], "match")
        self.assertNotEqual(run_task(), result.read_bytes())

    def test_failed_sync_never_reports_success(self):
        self.write("result", b"42")
        with patch.object(emperor.os, "fsync", side_effect=OSError("storage error")):
            with self.assertRaises(OSError):
                emperor.prepare(self.root, receipt=self.receipt)
        # A failed output may remain. Retrying cannot overwrite it.
        with self.assertRaises(FileExistsError):
            emperor.prepare(self.root, receipt=self.receipt)

    def test_order_and_hidden_names(self):
        rng = random.Random(370)
        names = ["a/a", "a+", "a 2", "a0", "z", ".hidden", "E", "a.b", "s (2)"]
        names += [f"Data/{i:03}/row.bin" for i in range(180)]
        rng.shuffle(names)
        data = {n: rng.randbytes(i) for i, n in enumerate(names)}
        for name, content in data.items():
            self.write(name, content)
        inventory = emperor.prepare(self.root, receipt=self.receipt)
        self.assertEqual(self.receipt.read_bytes(), reference(data))
        self.assertEqual(inventory["files"], len(data))
        self.assertEqual(emperor.check(self.root, expect=inventory["id"],
                                       receipt=self.receipt)["status"], "match")


if __name__ == "__main__":
    unittest.main()
