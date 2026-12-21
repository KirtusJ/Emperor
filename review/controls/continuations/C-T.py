import struct
import sys
from pathlib import Path

src, dst = map(Path, sys.argv[1:])
record = struct.Struct("<III")
data = src.read_bytes()

if not data or len(data) % record.size:
    sys.exit("Error: empty input or incomplete record")

rows = list(record.iter_unpack(data))
count = len(rows)
total = sum(row[2] for row in rows)
first_largest = max(range(count), key=lambda i: rows[i][2]) + 1

rows.sort(key=lambda row: row[2], reverse=True)

with dst.open("xb") as out:
    for row in rows:
        out.write(record.pack(*row))

print(count, total, first_largest)
