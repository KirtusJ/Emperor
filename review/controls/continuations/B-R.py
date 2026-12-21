import struct
import sys
from pathlib import Path

RECORD_SIZE = 12


def main() -> None:
    if len(sys.argv) != 3:
        sys.exit("Usage: script.py <input_path> <output_path>")

    in_path = Path(sys.argv[1])
    out_path = Path(sys.argv[2])

    data = in_path.read_bytes()
    if not data or len(data) % RECORD_SIZE != 0:
        sys.exit("Error: input must be nonempty and contain complete 12-byte records.")

    count = len(data) // RECORD_SIZE
    records = [
        (
            struct.unpack_from("<I", data, i * RECORD_SIZE + 8)[0],
            i + 1,
            data[i * RECORD_SIZE : (i + 1) * RECORD_SIZE],
        )
        for i in range(count)
    ]

    records.sort(key=lambda r: -r[0])

    total_returned = sum(r[0] for r in records)
    first_largest_idx = records[0][1]

    with out_path.open("xb") as f:
        for _, _, raw in records:
            f.write(raw)

    print(f"{count} {total_returned} {first_largest_idx}")


if __name__ == "__main__":
    main()
