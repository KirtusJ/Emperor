"""A changed or absent firmware input must stop the test before QEMU."""
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from boot_test import ROMS, snapshot
from receipt import require


def expect_stop():
    # A non-existent QEMU means a launch attempt also fails this control.
    p = subprocess.run([sys.executable, "-BSO", "boot_test.py"], capture_output=True,
                       cwd=Path(__file__).resolve().parent, timeout=10)
    require(p.returncode == 2 and not p.stdout and
            p.stderr.startswith(b"unsupported firmware input before boot "), "preflight")


if __name__ == "__main__":
    valid = snapshot()
    with TemporaryDirectory() as temp:
        root = Path(temp)
        os.environ["QEMU"] = str(root / "no-program")
        os.environ.pop("QEMU_ROM")
        expect_stop()
        os.environ["QEMU_ROM"] = str(root)
        expect_stop()
        for name in ROMS:
            (root / name).write_bytes(valid[name])
        for name in ROMS:
            p = root / name
            data = valid[name]
            p.write_bytes(bytes([data[0] ^ 1]) + data[1:])
            expect_stop()
            p.write_bytes(data + b"\0")
            expect_stop()
            p.write_bytes(data)
        require(valid == snapshot(), "unchanged inputs")
    print("12 refusals before boot and one matching set")
