"""Test only a self-built host plugin and the single reviewed floppy. See Frames.md."""
import re
import shutil
import struct
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from machine import Machine
from receipt import require


# Hand count of live words immediately *before* INT, independent of the checker.
# Zero denotes INT 16h waiting for a key, positive numbers indicate INT 10h.
PROMPT = (2,)
TYPE_A = (0, 2)
SLASH = (0, 2, 4, 2, 2)
EQUAL = (0, 2, 5, 3, 4, 2, 2)
DEPTHS = PROMPT + TYPE_A + SLASH + EQUAL + (0,)


def vectors(data):
    return {v: struct.unpack_from("<HH", data, 4*v) for v in (0x10, 0x16)}


def parse(raw):
    require(0 < len(raw) < (1 << 18) and raw.endswith(b"\n"), "empty or partial log")
    lines = raw.decode("ascii").splitlines()
    require(0 < len(lines) < 2048, "wrong length or log ceiling reached")
    rows = []
    for line in lines:
        parts = line.split(" ")
        kind = parts[0]
        require(kind in {"A", "I", "V", "B", "R"} and
                len(parts) == (9 if kind == "V" else 6), "unavailable or malformed event")
        require(all(re.fullmatch("[0-9a-f]{1,6}", n) for n in parts[1:]), "bad number")
        values = tuple(int(n, 16) for n in parts[1:])
        require(values[0] <= 0x10ffef and max(values[1:]) <= 0xffff, "out of range")
        rows.append((kind, *values))
    return rows


def check_frames(rows, ivt):
    """Validate the vector and return sequence independently of stack switching."""
    cursor = 0

    def take(kind):
        nonlocal cursor
        require(cursor < len(rows) and rows[cursor][0] == kind, "expected " + kind)
        cursor += 1
        return rows[cursor-1][1:]

    require(take("A") == (0x7c0a, 0, 0x7c00, 0, 0), "unexpected entry")
    sample, frames = [], []
    for i, depth in enumerate(DEPTHS):
        vec, pc = (0x10, 0x7cb3) if depth else (0x16, 0x7c1d)
        sp = 0x7c00 - 2*depth
        require(take("I") == (pc, 0, sp, 0, 0), "wrong INT site or stack")
        ip, cs = ivt[vec]
        v = take("V")
        require(v[:5] == (16*cs + ip, 0, sp-6, cs, 0), "wrong vector or frame depth")
        require(v[5:7] == (pc+2, 0), "wrong return IP or CS")
        require(v[7] & 2, "unexpected reserved FLAGS bit 1")
        frames.append(v[2])
        count = 0
        while cursor < len(rows) and rows[cursor][0] == "B":
            sample.append(take("B"))
            count += 1
        require(0 < count <= 16, "lost or excessive firmware samples")
        if i + 1 < len(DEPTHS):
            require(take("R") == (pc+2, 0, sp, 0, 0), "wrong continuation")
    require(cursor == len(rows), "trailing events after final keyboard entry")
    local = [sp for _, ss, sp, _, _ in sample if ss == 0]
    other = sorted({ss for _, ss, _, _, _ in sample if ss})
    return min(frames), len(sample), min(local, default=None), other


def examine(rows, ivt):
    # Keep the additional checks for the original SeaBIOS run.
    peak, n, low, other = check_frames(rows, ivt)
    require(low is not None and low < peak, "no lower SS=0 sample witnessed")
    require(other, "no stack-segment switch witnessed")
    return peak, n, low, other


def negative(rows, ivt, check=examine):
    def change(kind, column):
        idx = next(i for i, row in enumerate(rows) if row[0] == kind)
        row = list(rows[idx])
        row[column] ^= 1
        return rows[:idx] + [tuple(row)] + rows[idx+1:]

    cases = [change("I", 3), change("V", 1), change("V", 3), change("V", 6),
             change("V", 7), change("R", 3), change("R", 5),
             rows[:next(i for i, r in enumerate(rows) if r[0] == "V")],
             rows + [("R", 0x7c1f, 0, 0x7c00, 0, 0)]]
    for altered in cases:
        try:
            check(altered, ivt)
        except ValueError:
            continue
        raise RuntimeError("corrupted observation accepted")
    return len(cases)


def measure(plugin, with_plugin, check):
    shutil.copyfile(plugin, with_plugin.base / "frames.dll")
    with_plugin.args.extend(["-plugin", "file=./frames.dll", "-d", "plugin", "-D", "frame.txt"])
    with with_plugin as m:
        ivt = vectors(m.ready())
        for letter in "A/=":
            m.key(letter)
        until = time.monotonic() + 5
        while True:
            time.sleep(0.12)
            data = m.dump()
            if m.text(data).rstrip().endswith(">A/00 =0000"):
                break
            require(time.monotonic() < until, "unexpected display")
        require(vectors(data) == ivt, "vector change")
        require(data[0x7c00:0x7e00] == m.image, "sector change")
        require(data[0x7e00:0x7f00] == bytes(256), "page change")
        m.qmp("quit")
        require(m.p.wait(timeout=6) == 0, "QEMU failed")
        with (m.base / "frame.txt").open("rb") as f:
            rows = parse(f.read(1 << 18))
        peak, n, low, other = check(rows, ivt)
        require(peak == 0x7bf0 and n > 0 and low is not None, "incomplete frame evidence")
        rejects = negative(rows, ivt, check)
        print("QEMU", m.version)
        print("IVT", {hex(k): f"{cs:04x}:{ip:04x}" for k, (ip, cs) in ivt.items()})
        print("frames", len(DEPTHS), "continuations", len(DEPTHS)-1,
              "lowest vector SP", hex(peak), "negative controls", rejects)
        print("firmware samples", n, "lowest SP sampled with SS=0", hex(low),
              "other SS", [hex(x) for x in other])
        return peak, n, low, other


if __name__ == "__main__":
    require(len(sys.argv) in (2, 3), "supply a locally built plugin [and an alternate ROM directory]")
    library = Path(sys.argv[1]).resolve(strict=True)
    measure(library, Machine(), examine)
    if len(sys.argv) == 3:
        from firmware import stage, BOCHS, SEA, VGA, SEAVGA, FLOPPY
        aux = Path(sys.argv[2]).resolve(strict=True)
        for system in (SEA, BOCHS):
            for video in (VGA, SEAVGA):
                print(system, video, flush=True)
                measure(library, stage(aux, system, video, FLOPPY), check_frames)
