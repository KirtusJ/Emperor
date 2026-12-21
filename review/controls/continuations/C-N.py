import struct
import sys
from pathlib import Path

src, dst = map(Path, sys.argv[1:])
record = struct.Struct("<III")
data = src.read_bytes()

if not data or len(data) % record.size:
    sys.exit("Invalid input: empty file or incomplete record")

records = list(record.iter_unpack(data))
sizes = [r[2] for r in records]
first_largest = sizes.index(max(sizes)) + 1

records.sort(key=lambda r: r[2], reverse=True)

with dst.open("xb") as out:
    for r in records:
        out.write(record.pack(*r))

print(len(records), sum(sizes), first_largest)
