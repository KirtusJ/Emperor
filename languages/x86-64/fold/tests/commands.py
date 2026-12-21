"""Exercise the EF01 binary CLI and statically linked CRLF consumer."""
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent.parent


def expect(cmd, data, rc, result=b""):
    p = subprocess.run(cmd, input=data, capture_output=True, timeout=10)
    if p.returncode != rc or p.stdout != result or (rc == 0 and p.stderr):
        raise RuntimeError(cmd, p.returncode, p.stdout[:120], p.stderr[:120])


def main(checker, counter):
    samples = HERE / "examples"
    for case in ("pair", "mask", "lost-carry"):
        for abi, wrong in [("windows", "sysv"), ("sysv", "windows")]:
            image = (samples / f"{case}-{abi}.bin").read_bytes()
            cmd = [checker, "check", abi]
            expect(cmd, image, 0, image)
            expect([checker, "check", wrong], image, 2)
            expect([*cmd, "extra"], image, 3)
            expect(cmd, image + b"\x00", 2)
            expect(cmd, image[:-1], 2)
            expect(cmd, image * 3, 2)
    expect([checker, "explain", "sysv"], (samples / "pair-sysv.bin").read_bytes(), 0,
           b"offset\tbytes\tr8\tr10\tr11\tevent_consumed\n"
           b"24\t3\tByte\tByte\tByte\tfalse\n"
           b"27\t8\tByte\tByte\tBit\tfalse\n"
           b"35\t3\tByte\tByte\tBit\tfalse\n"
           b"38\t3\tByte\tByte\tBit\ttrue\n"
           b"41\t8\tByte\tBit\tBit\ttrue\n")
    # Presence checks only. Native tests in counter.rs call the fixed symbol.
    exe = Path(counter).read_bytes()
    bindings = [(samples / f"pair-{abi}.bin").read_bytes() in exe for abi in ("sysv","windows")]
    if bindings != [sys.platform == "linux", sys.platform == "win32"]:
        raise RuntimeError("unexpected fixed body", bindings)
    streams = [b"", b"\r", b"\n", b"\r\r\n", b"\r\n\r\n\r", bytes(range(256)),
               b"z"*32767 + b"\r\n\x00\x1a\xff\r\n", b"x\r\n\r\r\n"*150000]
    for data in streams:
        expect([counter], data, 0, (str(data.count(b"\r\n"))+"\n").encode())
    print("Six binary images, 37 command checks, fixed body present, eight byte streams passed")


if __name__ == "__main__":
    main(*sys.argv[1:])
