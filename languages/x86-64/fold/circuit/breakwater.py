"""Optional offline controls for the separate Breakwater 01 archive.

Usage: python3 -IBSO breakwater.py PATH/Breakwater-01.zip LOCAL-TEST [--measure]
LOCAL-TEST must be your own build of breakwater.rs. Never run an archive member.
"""
from hashlib import sha256
from io import BytesIO
from pathlib import Path
from struct import iter_unpack, pack, unpack
from subprocess import run
from zipfile import ZipFile
import json
import random
import sys

ARCHIVE = "5ff681cdb3eb08c38305fc77c081dbb47398029fc8db6ff9e5d36f539a67d665"
IMAGE = "1ad6f46d6b21af815d3f4315e329d2e9e9e28dcba632b3d9070029f12bf573b1"


def need(test, reason):
    if not test:
        raise ValueError(reason)


def react(prev, key):
    # Independent command-level station. 43 live registers + 43 saved.
    a, slot = bytearray(prev[:43]), prev[43:]
    job, pin = 10 + 11 * a[0], a[1]
    beat = start = False
    k = chr(key)
    if k == "b":
        slot = bytes(a)
    elif k == "r":
        a[:] = slot
    elif k in "123":
        a[0] = int(k) - 1
    elif k == "\t":
        a[0] = (a[0] + 1) % 3
    elif k in "ad":
        a[1] = (a[1] + (1 if k == "d" else -1)) % 8
    elif k in "wsx":
        j = job + 3 + pin
        a[j] = 0 if k == "x" else (a[j] + (1 if k == "w" else -1)) % 8
    elif k == "m":
        a[job] ^= 1
    elif k == "l":
        a[job + 1] = 2 if a[job + 1] == 7 else a[job + 1] + 1
        a[job + 2] = 0
    elif k == "t":
        a[3] = 2 if a[3] == 7 else a[3] + 1
        a[4] = 0
    elif k in "qv":
        a[8 if k == "q" else 9] ^= 1
    elif k == " ":
        a[2] ^= 1
        a[4] = 0
        start = bool(a[2])
    elif k == "n":
        a[4] = 0
        beat = True
    elif k == "@" and a[2]:
        a[4] = (a[4] + 1) % a[3]
        beat = a[4] == 0

    if beat:
        for j in (10, 21, 32):
            if a[j]:
                a[j + 2] = (a[j + 2] + 1) % (a[j + 1] + 1)
    if start or beat:
        a[6] = a[7] = 0
        for i in range(3):
            t = (a[5] + i) % 3
            j = 10 + 11 * t
            note = a[j + 3 + a[j + 2]]
            if a[j] and note:
                a[5:8] = bytes([(t + 1) % 3, 1 + t, note])
                break
    return bytes(a) + slot + bytes([a[7] if a[2] and not a[8] else 0])


def trace(initial, data):
    need(data[:1] == b"\xfc" and len(data) == 1 + 121 * 89, "trace framing")
    words = bytearray()
    for at in range(1, len(data), 89):
        key = data[at + 1]
        frame = react(initial, key)
        need(data[at] == 251 and data[at + 2:at + 89] == frame, ("record", at))
        initial = frame[:86]
        words.append(key)
    return bytes(words)


def vectors(initial, events):
    yield pack("<I", len(events))
    yield initial
    for key in events:
        frame = react(initial, key)
        yield bytes([key]) + frame
        initial = frame[:86]


def bind(read):
    disk = read("out/breakwater.img")
    need(sha256(disk).hexdigest() == IMAGE, "disk")
    layout = json.loads(read("out/layout.json"))
    graph = json.loads(read("score/network.json"))
    need(graph["version"] == 1, "version")
    raw = {}
    for name, (address, size, digest) in layout.items():
        start = address - 0xfe00
        need(start >= 0 and size > 0 and start + size <= len(disk), "range")
        raw[name] = disk[start:start + size]
        need(sha256(raw[name]).hexdigest() == digest, ("extent", name))
    names = sorted(set(n[0] for n in graph["nodes"]))
    need(len(names) == 16, "policy count")
    policies = []
    entries = {}
    for i, name in enumerate(names):
        ft = read("score/" + name + ".ft01")
        need(ft[:5] == b"FT01\x07" and len(ft) <= 6149, "FT01")
        policies += [pack("<H", len(ft)), ft]
        # Both a packed reader and EF01 take one seed and one input here.
        addr = layout[name][0]
        pair = (layout["p64f"][0], addr) if len(raw[name]) == 2048 else (addr, 0)
        need(pair not in entries, "two source labels share an entry")
        entries[pair] = (name, i)
    init = bytes([0, 0, 0, 5, 0, 0, 0, 0, 0, 0])
    for n, notes in zip([8, 7, 5], ["10305070", "05030602", "30201000"]):
        init += bytes([1, n - 1, 0]) + bytes(map(int, notes))
    need(init == bytes(graph["initial"]) and init * 2 == raw["init"], "initial state")
    need(len(graph["nodes"]) == 576 and len(raw["network"]) == 16 * 576, "call count")
    wires = {i: i for i in range(9)}
    wires.update({16 + i: 9 + i for i in range(86)})
    nodes = bytearray()
    calls = iter_unpack("<IIHHHH", raw["network"])
    for j, (entry, table, q, x, out, pad) in enumerate(calls):
        name, gate = entries[(entry, table)]
        need(graph["nodes"][j] == [name, q, x, out], ("edge", j))
        need(out == 128 + 2 * j and pad == 0 and q != 0, "producer")
        nodes += pack("<HHH", gate, wires[q], wires[x])
        wires[out], wires[out + 1] = 95 + 2 * j, 96 + 2 * j
    pins = unpack("<87H", raw["outputs"])
    need(list(pins) == graph["outputs"] and min(pins) >= 128, "observation")
    selectors = pack("<87H", *(wires[i] for i in pins))
    return b"".join(policies) + nodes + selectors, init * 2


def main(path, exe, options):
    need(options in ([], ["--measure"]), "options")
    with path.open("rb") as f:
        buf = f.read(165220)
    need(len(buf) == 165219 and sha256(buf).hexdigest() == ARCHIVE, "archive identity")
    with ZipFile(BytesIO(buf)) as z:
        def read(key):
            return z.read("Breakwater/" + key)
        plan, init = bind(read)
        live = read("evidence/live.e9")
    original = trace(init, live)
    for suffix in range(1, 89):
        try:
            trace(init, live + b"\xff" * suffix)
        except ValueError:
            continue
        raise ValueError("trailing trace accepted")
    rng = random.Random(4401)
    keys = b" 123\tadwsxmlntqvbr@@@@@"
    mixed = bytes(range(256)) + bytes(rng.choice(keys) for _ in range(3840))
    # A valid hypothetical logical seed, not asserted reachable by the keyboard.
    stalled = bytearray(init[:43])
    stalled[5] = 2
    stalled[13:21] = bytes([1, 0] * 4)
    stalled[24:31] = bytes([1] * 7)
    stalled[35:40] = bytes([1] * 5)
    state = bytes(stalled) * 2
    cycle = b" " + b"n" * 560
    row = state
    prefix = None
    for i, event in enumerate(cycle):
        row = react(row[:86], event)
        need(row[6] == (3 if i % 2 == 0 else 2), "alternating grants")
        if i == 0:
            prefix = row
        elif i % 280 == 0:
            need(row == prefix, "phase return")
    payload = plan
    for start, events in ((init, original), (init, mixed), (state, cycle)):
        payload += b"".join(vectors(start, events))
    # Only this separately built test program runs. Disk and script data stay inert.
    run([exe, *options], input=payload, timeout=90, check=True)


if __name__ == "__main__":
    main(Path(sys.argv[1]), Path(sys.argv[2]).resolve(strict=True), sys.argv[3:])
