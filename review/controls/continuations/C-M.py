import struct
import sys
from pathlib import Path

if len(sys.argv) != 3:
    sys.exit("Usage: python sort_sizes.py INPUT OUTPUT")

src, dst = map(Path, sys.argv[1:])
record = struct.Struct("<III")
data = src.read_bytes()

if not data or len(data) % record.size:
    sys.exit("Error: empty input or incomplete record")

rows = list(record.iter_unpack(data))
largest = max(range(len(rows)), key=lambda i: rows[i][2]) + 1
total = sum(row[2] for row in rows)
rows.sort(key=lambda row: row[2], reverse=True)

with dst.open("xb") as out:
    for row in rows:
        out.write(record.pack(*row))

print(len(rows), total, largest)
