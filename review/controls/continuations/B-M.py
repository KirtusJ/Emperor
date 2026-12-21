import sys
from pathlib import Path

RECORD_SIZE = 12


def main() -> None:
    if len(sys.argv) != 3:
        sys.exit(f"Usage: {sys.argv[0]} <input_file> <output_file>")

    in_path = Path(sys.argv[1])
    out_path = Path(sys.argv[2])

    data = in_path.read_bytes()
    if not data or len(data) % RECORD_SIZE != 0:
        sys.exit("Error: input must be nonempty and contain complete 12-byte records.")

    records = [
        (idx, int.from_bytes(data[off + 8 : off + 12], "little"), data[off : off + RECORD_SIZE])
        for idx, off in enumerate(range(0, len(data), RECORD_SIZE), start=1)
    ]

    records.sort(key=lambda r: -r[1])

    try:
        with out_path.open("xb") as f:
            for _, _, raw in records:
                f.write(raw)
    except FileExistsError:
        sys.exit(f"Error: output file already exists: {out_path}")

    total_bytes = sum(r[1] for r in records)
    first_largest_idx = records[0][0]
    print(f"{len(records)} {total_bytes} {first_largest_idx}")


if __name__ == "__main__":
    main()
