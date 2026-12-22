"""End-to-end checks of state and count at EOF on arbitrary binary stdin."""
import itertools
import subprocess
import sys
from pathlib import Path


def reference(data):
    # Count intervening backslashes, independently of the block reducer.
    inside = False
    slashes = hits = 0
    for b in data:
        if b == 92:
            slashes += 1
            continue
        if b == 34:
            inside = inside and slashes % 2 == 1 or not inside
        elif b == 58 and not inside:
            hits += 1
        slashes = 0
    return (2 if inside and slashes % 2 else int(inside), hits)


def inputs():
    yield b""
    yield b'{"x":[{"a":1,"a":2}],"x":"a:\\"b"}'
    yield b"::\x00\x80\xff:"
    yield bytes(range(256)) * 128
    yield b"".join(map(bytes, itertools.product((34, 58, 92, 255), repeat=8)))
    for length in [63, 64, 65, 16383, 16384, 16385, 32769]:
        head = b':"' + b'a' * (length - 3) + b"\\"
        yield head
        yield head + b'"::":'
        yield head + b'\\"::"'


def main(executable):
    for i, data in enumerate(inputs(), 1):
        state, hits = reference(data)
        got = subprocess.run([str(executable)], input=data, capture_output=True, timeout=15)
        if (got.returncode or got.stderr or
                got.stdout.replace(b"\r\n", b"\n") != f"{state} {hits}\n".encode("ascii")):
            raise ValueError((i, len(data), state, hits, got))
    print(i, "binary streams agreed, including open and pending states")


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve(strict=True))
