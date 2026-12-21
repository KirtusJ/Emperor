"""Freeze the five inputs before execution. Never fetch or replace files."""

from argparse import ArgumentParser
from hashlib import sha256
from pathlib import Path

DATA = """emoji 669326 623275 1d8a944f88d7952f7ef7c5167fef3c67995bcae24543949710231b03a201acda
layout 2318308 1974996 cfb1def5bf1594d59080a26d8d03c2670bb3116490ab57ef6e131b166a7c832f
ascii 1048576 1048576 17b08269fd437b655d318c05c440dbab79afec7f92c056472a59a8d7208ce389
random 1048576 993228 03e7849b6f19f50ec1b8b4c09e61c4618b9140a8919145ce4a341f58fadc4058
late 1048576 393216 279887d37022ab3f84bdb2e853cde05327ff63f528025be02fe6094616ee379d"""


def fixtures(emoji, layout):
    yield emoji.read_bytes()
    yield layout.read_bytes()
    yield b"k" * 1048576
    x = 0x3cad5261
    out = bytearray()
    for _ in range(1048576):
        x = (1664525 * x + 1013904223) % (2**32)
        out.append(x >> 24)
    yield bytes(out)
    yield bytes.fromhex("f0908080f48f802e") * 131072


def main():
    p = ArgumentParser()
    for name in ["emoji", "layout", "destination"]:
        p.add_argument(name, type=Path)
    a = p.parse_args()
    if a.destination.exists():
        raise ValueError("choose a new directory")
    if a.emoji.stat().st_size != 669326 or a.layout.stat().st_size != 2318308:
        raise ValueError("source length")
    items = {}
    for line, data in zip(DATA.splitlines(), fixtures(a.emoji, a.layout), strict=True):
        name, length, count, digest = line.split()
        actual = len(data), len(data.decode("utf-8", errors="replace")), sha256(data).hexdigest()
        if (int(length), int(count), digest) != actual:
            raise ValueError((name, actual))
        items[name] = data
    if len(items) != 5:
        raise ValueError("incomplete input set")
    a.destination.mkdir()
    for name, data in items.items():
        path = a.destination / (name+".data")
        with path.open("xb") as f:
            f.write(data)
        if path.read_bytes() != data:
            raise OSError("short write")
    print(DATA)


if __name__ == "__main__":
    main()
