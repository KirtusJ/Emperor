import sys
from pathlib import Path
from struct import Struct

source, destination = map(Path, sys.argv[1:])
record = Struct("<III")
data = source.read_bytes()

if not data or len(data) % record.size:
    sys.exit("Error: empty input or incomplete record")

records = list(record.iter_unpack(data))
sizes = [r[2] for r in records]
largest_index = sizes.index(max(sizes)) + 1

records.sort(key=lambda r: r[2], reverse=True)

with destination.open("xb") as output:
    for r in records:
        output.write(record.pack(*r))

print(len(records), sum(sizes), largest_index)
