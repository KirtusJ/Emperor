#!/usr/bin/env python3
import struct
import sys
from pathlib import Path

RECORD_SIZE = 12


def main() -> int:
    if len(sys.argv) != 3:
        print(f"usage: {sys.argv[0]} <input_file> <output_file>", file=sys.stderr)
        return 2

    src, dst = Path(sys.argv[1]), Path(sys.argv[2])

    try:
        data = src.read_bytes()
    except OSError as exc:
        print(f"error reading input: {exc}", file=sys.stderr)
        return 1

    if not data or len(data) % RECORD_SIZE != 0:
        print("error: input must be nonempty and a multiple of 12 bytes", file=sys.stderr)
        return 1

    records = [
        (struct.unpack_from("<I", data, off + 8)[0], idx, data[off : off + RECORD_SIZE])
        for idx, off in enumerate(range(0, len(data), RECORD_SIZE), start=1)
    ]

    total_returned = sum(r[0] for r in records)
    records.sort(key=lambda r: -r[0])

    try:
        with dst.open("xb") as out:
            for _, _, raw in records:
                out.write(raw)
    except FileExistsError:
        print(f"error: output file already exists: {dst}", file=sys.stderr)
        return 1
    except OSError as exc:
        print(f"error writing output: {exc}", file=sys.stderr)
        return 1

    print(f"{len(records)} {total_returned} {records[0][1]}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
