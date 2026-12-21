"""Local QEMU session for one reviewed, read-only floppy. No host disk or network."""
import json
import os
from pathlib import Path
from queue import Empty, Queue
import shutil
import subprocess
from tempfile import TemporaryDirectory
import threading
import time

from receipt import require, sector


def command(path):
    exe = os.environ.get("QEMU", "qemu-system-x86_64")
    firmware = os.environ.get("QEMU_ROM")
    return [shutil.which(exe) or exe, *(["-L", firmware] if firmware else []),
            "-machine", "pc,accel=tcg", "-cpu", "qemu64", "-m", "32M",
            "-nodefaults", "-no-user-config", "-no-reboot", "-nic", "none",
            "-monitor", "none", "-serial", "none", "-parallel", "none", "-device", "VGA",
            "-boot", "order=a,strict=on",
            "-drive", f"if=floppy,format=raw,file={path},readonly=on"]


class Machine:
    @staticmethod
    def contents():
        return sector()

    def __init__(self):
        self.results = Queue()
        self.image = self.contents()
        self.work = TemporaryDirectory()
        self.base = Path(self.work.name)
        (self.base / "pbos.bin").write_bytes(self.image)
        self.log = (self.base / "log").open("wb")
        self.args = command("pbos.bin") + ["-display", "none", "-qmp", "stdio"]

    def ingest(self):
        for line in self.p.stdout:
            self.results.put(json.loads(line))
        self.results.put(None)

    def message(self):
        while True:
            try:
                obj = self.results.get(timeout=5)
            except Empty as exc:
                raise RuntimeError("QEMU timeout") from exc
            if obj is None:
                raise RuntimeError((self.base / "log").read_text(errors="replace")[-600:])
            if "event" not in obj:
                return obj

    def qmp(self, operation, **args):
        blob = json.dumps({"execute": operation, "arguments": args})
        self.p.stdin.write((blob + "\n").encode())
        self.p.stdin.flush()
        result = self.message()
        require("return" in result, str(result))
        return result["return"]

    def __enter__(self):
        try:
            self.p = subprocess.Popen(self.args, cwd=self.base, stdin=subprocess.PIPE,
                                      stdout=subprocess.PIPE, stderr=self.log,
                                      creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
            self.reader = threading.Thread(target=self.ingest, daemon=True)
            self.reader.start()
            self.version = self.message()["QMP"]["version"]
            self.qmp("qmp_capabilities")
            return self
        except BaseException:
            self.close()
            raise

    def close(self):
        if hasattr(self, "p"):
            if self.p.poll() is None:
                self.p.terminate()
                try:
                    self.p.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    self.p.kill()
                    self.p.wait(timeout=5)
            if hasattr(self, "reader"):
                self.reader.join(timeout=3)
            self.p.stdin.close()
            self.p.stdout.close()
        self.log.close()
        self.work.cleanup()

    def __exit__(self, *exc):
        self.close()

    def dump(self):
        self.qmp("stop")
        try:
            self.qmp("pmemsave", val=0, size=1 << 20, filename="first.bin")
            data = (self.base / "first.bin").read_bytes()
            require(len(data) == (1 << 20), "partial memory sample")
            return data
        finally:
            self.qmp("cont")

    @staticmethod
    def text(data):
        return bytes(data[0xb8000:0xb8000 + 4000:2]).decode("cp437")

    def ready(self):
        until = time.monotonic() + 12
        while time.monotonic() < until:
            time.sleep(0.15)
            data = self.dump()
            if data[0x7c00:0x7e00] == self.image and self.text(data).rstrip().endswith(">"):
                return data
        raise RuntimeError("boot timeout: " + self.text(data).rstrip()[-220:])

    def key(self, letter):
        codes = {":": ["shift", "semicolon"], "=": ["equal"],
                 "/": ["slash"], ".": ["dot"], "\r": ["ret"]}
        names = codes.get(letter, (["shift"] if letter.isupper() else []) + [letter.lower()])
        self.qmp("send-key", keys=[dict(type="qcode", data=n) for n in names],
                 **{"hold-time": 12})
        time.sleep(0.037)


class Control(Machine):
    """Fixed second guest. See reference/control.s for its source."""
    @staticmethod
    def contents():
        return bytes.fromhex(
            "31c08ed88ed0bc007cfbb03ee8280030e4cd16e821003c3d74063c2f75f1eb08"
            "b030e81200e80f00b030e80a00e80700b020e80200ebd850b40ebb0700cd1058c3"
        ).ljust(510, b"\0") + b"\x55\xaa"
