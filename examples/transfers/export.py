"""Export the three size columns. The original TSV stays authoritative."""

import csv
import struct
import sys
from pathlib import Path


def export(log):
    with log.open(encoding="utf-8", newline="") as stream:
        rows = csv.DictReader(stream, delimiter="\t")
        return b"".join(
            struct.pack("<III", int(row["body_bytes"]), int(row["normalized_characters"]),
                        int(row["returned_bytes"]))
            for row in rows
        )


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("usage: python export.py readings.tsv new.bin")
    data = export(Path(sys.argv[1]))
    with Path(sys.argv[2]).open("xb") as out:
        out.write(data)
