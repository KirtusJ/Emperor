"""Test one saved control. No executable loader is required."""
from pathlib import Path
from hashlib import sha256
from argparse import ArgumentParser
import subprocess

HERE = Path(__file__).resolve().parent
PIN = "99968870548c6ad4c6582802d5e31bc7adffe201cc714915c248fed112970d05"
BENCHMARK = "48f6085a5d28a1cf7c92c2a9bb0f0848737de6d5a4291018819e10db0d75e06e"


def require(ok, message):
    if not ok:
        raise ValueError(message)


def fixed(data):
    require(len(data) == 430 and sha256(data).hexdigest() == PIN, "changed control")
    return data[:110], data[110:366], data[366:]


def policy():
    wire = (HERE.parent / "spans.ft01").read_bytes()
    seals = (HERE.parent / "windows.sf01").read_bytes()
    require(wire[:5] == b"FT01\x0b" and seals[:6] == b"SF01\x02\x0b", "metadata")
    states = seals[6:]
    require(len(states) == len(set(states)) == 12 and max(states) < 16, "states")
    table = {}
    pos = 5
    for state in states:
        lo = 0
        while lo < 256:
            end, nxt, bit = wire[pos:pos+3]
            pos += 3
            require(lo <= end and bit <= 1, "run")
            for b in range(lo, end+1):
                table[state, b] = states[nxt], bit
            lo = end+1
    require(pos == len(wire), "extra data")
    return states, table, wire+seals


def changed_bits(classes, group, table):
    # Compute the influence of one table bit on the entire transition
    # relation. Invert the observation map once, then count distinct bits.
    c_bits, g_bits = set(), set()
    for (state, b), (nxt, bit) in table.items():
        col = classes[b] & 3
        offset = state*4
        cell = group[offset+col]
        require((cell & 15, cell >> 4) == (nxt, bit), (state, b))
        for j in range(8):
            other = group[offset+((classes[b] ^ (1 << j)) & 3)]
            if cell != other:
                c_bits.add((b, j))
            mask = cell ^ (1 << j)
            if (mask & 15, mask >> 4) != (nxt, bit):
                g_bits.add((offset+col, j))
    return len(c_bits), len(g_bits)


def evidence(exe, lean):
    data = (HERE / "layout.bin").read_bytes()
    _, classes, group = fixed(data)
    states, table, suffix = policy()
    influence = changed_bits(classes, group, table)
    require(influence == (512, 288), influence)
    print("Bits affecting at least one transition, classes and groups", influence)
    # Byte-level identity is stricter than matching behavior.
    for i in range(len(data)):
        altered = bytearray(data)
        altered[i] ^= 1
        try:
            fixed(altered)
        except ValueError:
            continue
        raise ValueError(i)
    print(len(states)*256, "edges and", len(data), "identity refusals")
    if exe:
        # Positions in ONE local benchmark only. Never execute the file.
        require(exe.stat().st_size == 5200985, "different build size")
        image = exe.read_bytes()
        require(sha256(image).hexdigest() == BENCHMARK, "different build")
        blocks = [(0x96f0, 110), (0xbad0c, 256), (0xbbe0c, 64)]
        require(b"".join(image[o:o+n] for o, n in blocks) == data, "slice")
        print("Pinned build slices matched.")
    if lean:
        cmd = ["lake", "env", "lean", "-s", "64000", "--run", HERE / "Control.lean"]
        r = subprocess.run(cmd, cwd=lean, capture_output=True, timeout=210)
        require(not r.stderr and not r.returncode and r.stdout == data + suffix,
                (r.returncode, r.stdout[:100], r.stderr[:180]))
        print(len(r.stdout), "bytes matched the Lean fixture.")


if __name__ == "__main__":
    ap = ArgumentParser()
    ap.add_argument("--benchmark", type=Path)
    ap.add_argument("--lean", type=Path)
    args = ap.parse_args()
    evidence(args.benchmark, args.lean)
