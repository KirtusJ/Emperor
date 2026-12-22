"""Local staging and QMP controls. No emulator, firmware or plugin is run."""
from io import BytesIO
import json
import os
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import boot_test
import firmware
import machine


class HostTests(unittest.TestCase):
    def setUp(self):
        self.enterContext(patch.dict(os.environ, QEMU_ROM="test-only"))
        self.popen = self.enterContext(patch.object(
            machine.subprocess, "Popen", side_effect=AssertionError("unexpected launch")))

    def stream(self, data):
        self.popen.side_effect = None
        self.popen.return_value = SimpleNamespace(
            stdin=BytesIO(), stdout=BytesIO(data), poll=lambda: 0)
        return self.popen.return_value

    def test_drive(self):
        args = machine.command(Path("a,b,,c.bin"))
        self.assertEqual(args[args.index("-drive") + 1],
                         "if=floppy,format=raw,file=a,,b,,,,c.bin,readonly=on")
        self.assertEqual(args[args.index("-nic") + 1], "none")

    def test_rom_directory_required_before_read(self):
        with patch.object(firmware, "pinned", side_effect=AssertionError("unexpected read")):
            for value in (None, ""):
                if value is None:
                    os.environ.pop("QEMU_ROM")
                else:
                    os.environ["QEMU_ROM"] = value
                with self.assertRaisesRegex(ValueError, "QEMU_ROM is required"):
                    firmware.stage(Path("."), firmware.SEA, firmware.SEAVGA, 512)
                with self.assertRaisesRegex(ValueError, "QEMU_ROM is required"):
                    boot_test.snapshot()

    def test_cleanup_before_launch(self):
        work = machine.TemporaryDirectory()
        with patch.object(machine, "TemporaryDirectory", return_value=work), \
             patch.object(machine, "command", side_effect=OSError("test setup")):
            with self.assertRaisesRegex(OSError, "test setup"):
                machine.Machine()
        self.assertFalse(Path(work.name).exists())
        vm = machine.Machine()
        with patch.object(firmware, "Machine", return_value=vm), \
             patch.object(firmware, "pinned", return_value=b"test"), \
             patch.object(Path, "write_bytes", side_effect=OSError("test write")):
            with self.assertRaisesRegex(OSError, "test write"):
                firmware.stage(Path("."), firmware.SEA, firmware.SEAVGA, 512)
        self.assertFalse(vm.base.exists())
        vm = machine.Machine()
        with self.assertRaises(KeyError):
            boot_test.stage(lambda: vm, {})
        self.assertFalse(vm.base.exists())
        vm = machine.Machine()
        with self.assertRaises(FileNotFoundError):
            vm.stage_plugin(vm.base / "absent", "frames")
        self.assertFalse(vm.base.exists())

    def test_plugin_names(self):
        vm = machine.Machine()
        self.addCleanup(vm.close)
        source = vm.base / "sample"
        source.write_bytes(b"inert staging test")
        for platform, suffix in [("linux", ".so"), ("win32", ".dll"), ("darwin", ".dylib")]:
            for plugin, log in [("trace", "writes.txt"), ("frames", "frame.txt")]:
                with patch.object(sys, "platform", platform):
                    vm.stage_plugin(source, plugin)
                target = plugin + suffix
                self.assertEqual(vm.args[-6:], ["-plugin", "file=./" + target,
                                                "-d", "plugin", "-D", log])
                self.assertEqual((vm.base / target).read_bytes(), source.read_bytes())

    def test_launch_failure_closes_log(self):
        vm = machine.Machine()
        self.popen.side_effect = OSError("test launch")
        with self.assertRaisesRegex(OSError, "test launch"), vm:
            self.fail("unexpected entry")
        self.assertTrue(self.popen.call_args.kwargs["stderr"].closed)
        self.assertFalse(vm.base.exists())

    def test_reader_failure_reaches_caller(self):
        for line in [b"not JSON", b"\xff", b"null", b"[]", b"123"]:
            with self.subTest(line=line):
                p = self.stream(line + b"\n")
                vm = machine.Machine()
                with self.assertRaisesRegex(RuntimeError, "QMP reader failed") as caught, vm:
                    self.fail("unexpected entry")
                self.assertIsInstance(caught.exception.__cause__, ValueError)
                self.assertTrue(p.stdin.closed and p.stdout.closed)
                self.assertFalse(vm.base.exists())

    def test_reader_start_failure_releases_pipes(self):
        vm = machine.Machine()
        p = self.stream(b"")
        with patch.object(machine.threading.Thread, "start", side_effect=RuntimeError("test thread")):
            with self.assertRaisesRegex(RuntimeError, "test thread"), vm:
                self.fail("unexpected entry")
        self.assertTrue(p.stdin.closed and p.stdout.closed)
        self.assertFalse(vm.base.exists())

    def test_handshake_events_and_eof(self):
        p = self.stream(b'{"QMP":{"version":{"qemu":1}}}\n{"event":"test"}\n'
                        b'{"return":{}}\n{"event":"test"}\n{"return":42}\n')
        with machine.Machine() as vm:
            self.assertEqual(vm.version, {"qemu": 1})
            self.assertEqual(vm.qmp("query-status"), 42)
            sent = [json.loads(line)["execute"] for line in p.stdin.getvalue().splitlines()]
            self.assertEqual(sent, ["qmp_capabilities", "query-status"])
            with self.assertRaisesRegex(RuntimeError, "QEMU closed the QMP stream"):
                vm.message()
        self.assertTrue(p.stdin.closed and p.stdout.closed)
        self.assertFalse(vm.base.exists())


if __name__ == "__main__":
    unittest.main()
