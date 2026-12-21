#!/usr/bin/env python3
import struct
import sys
from pathlib import Path

RECORD_SIZE = 12
UNPACK_DELIVERED = struct.Struct("<8xI").unpack_from


def main() -> int:
    if len(sys.argv) != 3:
        print(f"Usage: {sys.argv[0]} <input_path> <output_path>", file=sys.stderr)
        return 1

    in_path = Path(sys.argv[1])
    out_path = Path(sys.argv[2])

    data = in_path.read_bytes()
    if not data or len(data) % RECORD_SIZE != 0:
        print("Error: input must be nonempty and a multiple of 12 bytes", file=sys.stderr)
        return 1

    records = [
        (UNPACK_DELIVERED(data, offset)[0], idx, data[offset : offset + RECORD_SIZE])
        for idx, offset in enumerate(range(0, len(data), RECORD_SIZE), start=1)
    ]

    records.sort(key=lambda r: -r[0])

    try:
        with out_path.open("xb") as f:
            for _, _, raw in records:
                f.write(raw)
    except FileExistsError:
        print(f"Error: output file already exists: {out_path}", file=sys.stderr)
        return 1

    count = len(records)
    total_bytes = sum(r[0] for r in records)
    first_largest_index = records[0][1]
    print(f"{count} {total_bytes} {first_largest_index}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
